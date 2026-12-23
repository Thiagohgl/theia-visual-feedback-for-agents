use block2::RcBlock;
use image::RgbaImage;
use objc2::{AnyThread, runtime::Bool};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGEvent, CGImage, CGImageAlphaInfo,
    kCGColorSpaceSRGB,
};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration,
};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

pub(super) fn authorize_mic() -> Result<(), String> {
    // AVFoundation returns the existing decision without re-prompting.
    let audio = unsafe { AVMediaTypeAudio }.ok_or("Audio capture is unavailable.")?;
    let granted = match unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) } {
        AVAuthorizationStatus::Authorized => true,
        AVAuthorizationStatus::NotDetermined => {
            let (tx, rx) = channel();
            let reply = RcBlock::new(move |allow: Bool| {
                let _ = tx.send(allow.as_bool());
            });
            unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &reply) };
            rx.recv_timeout(Duration::from_secs(90))
                .map_err(|_| "Timed out waiting for microphone access.")?
        }
        _ => false,
    };
    if granted {
        Ok(())
    } else {
        Err("Enable Microphone for Theia in System Settings > Privacy & Security.".into())
    }
}

/// Capture the display under the pointer, excluding Theia's own windows.
/// Call on a worker thread to keep the UI responsive to permission prompts.
pub fn screen() -> Result<RgbaImage, String> {
    let cursor = CGEvent::new(None).map(|event| CGEvent::location(Some(&event)));
    let (tx, rx) = channel();
    let reply = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            // ScreenCaptureKit lends the content and error objects for this callback only.
            if let Some(content) = unsafe { content.as_ref() } {
                capture(content, cursor, tx.clone());
            } else {
                let _ = tx.send(Err(capture_error(unsafe { error.as_ref() })));
            }
        },
    );
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&reply) };
    rx.recv_timeout(Duration::from_secs(90))
        .map_err(|_| "Screen capture timed out.".to_string())?
}

fn capture_error(error: Option<&NSError>) -> String {
    match error {
        Some(e) if e.code() == -3801 => String::from(
            "Enable Screen & System Audio Recording for Theia in System Settings > Privacy & Security.",
        ),
        Some(e) => format!("Screen capture failed. {}", e.localizedDescription()),
        None => "Screen capture returned no image.".into(),
    }
}

fn capture(
    content: &SCShareableContent,
    cursor: Option<CGPoint>,
    tx: Sender<Result<RgbaImage, String>>,
) {
    let displays = unsafe { content.displays() };
    let display = displays
        .iter()
        .find(|display| {
            let bounds = unsafe { display.frame() };
            cursor.is_some_and(|p| {
                (bounds.origin.x..bounds.origin.x + bounds.size.width).contains(&p.x)
                    && (bounds.origin.y..bounds.origin.y + bounds.size.height).contains(&p.y)
            })
        })
        .or_else(|| displays.firstObject());
    let Some(display) = display else {
        let _ = tx.send(Err("No screen found.".into()));
        return;
    };
    let own_apps: Vec<_> = unsafe { content.applications() }
        .iter()
        .filter(|app| unsafe { app.processID() } == std::process::id() as i32)
        .collect();
    let reply = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
        // Convert borrowed pixels to owned RGBA before returning to ScreenCaptureKit.
        let result = match unsafe { image.as_ref() } {
            Some(image) => rgba(image),
            None => Err(capture_error(unsafe { error.as_ref() })),
        };
        let _ = tx.send(result);
    });
    // These APIs require macOS 14+. The system copies the completion block.
    unsafe {
        let filter = SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::from_retained_slice(&own_apps),
            &NSArray::new(),
        );
        let config = SCStreamConfiguration::new();
        let scale = f64::from(filter.pointPixelScale()).max(1.0);
        let size = display.frame().size;
        config.setWidth((size.width * scale).round() as usize);
        config.setHeight((size.height * scale).round() as usize);
        config.setShowsCursor(false);
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            &filter,
            &config,
            Some(&reply),
        );
    }
}

fn rgba(image: &CGImage) -> Result<RgbaImage, String> {
    let width = CGImage::width(Some(image));
    let height = CGImage::height(Some(image));
    let mut pixels = RgbaImage::new(width as u32, height as u32);
    let color_space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .ok_or("sRGB is unavailable.")?;
    // The buffer owns width * height RGBA pixels and outlives this context.
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&color_space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .ok_or("Could not allocate the screenshot bitmap.")?;
    let rect = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(width as f64, height as f64),
    );
    CGContext::draw_image(Some(&context), rect, Some(image));
    drop(context);
    Ok(pixels)
}

#[test]
fn screenshot_preserves_color_and_row_order() {
    use objc2_core_graphics::{CGBitmapContextCreateImage, CGImageByteOrderInfo};

    // Two rows of opaque BGRA pixels with extra bytes at the end of each row.
    let mut bgra = [0u8, 0, 255, 255, 0, 0, 0, 0, 255, 0, 0, 255, 0, 0, 0, 0];
    let colors = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).unwrap();
    let source = unsafe {
        CGBitmapContextCreate(
            bgra.as_mut_ptr().cast(),
            1,
            2,
            8,
            8,
            Some(&colors),
            CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0,
        )
    }
    .unwrap();
    let image = CGBitmapContextCreateImage(Some(&source)).unwrap();
    let output = rgba(&image).unwrap();
    assert_eq!(output.dimensions(), (1, 2));
    assert_eq!(output.into_raw(), [255, 0, 0, 255, 0, 0, 255, 255]);
}
