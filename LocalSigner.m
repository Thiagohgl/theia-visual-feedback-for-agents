#import <Foundation/Foundation.h>
#import <Security/Security.h>

// macOS Security.framework SPI, used only by the local build tool.
// codesign skips identities that aren't in the system trust chain.
extern OSStatus SecCodeSignerCreate(CFDictionaryRef, SecCSFlags, CFTypeRef *);
extern OSStatus SecCodeSignerAddSignatureWithErrors(CFTypeRef, SecStaticCodeRef, SecCSFlags, CFErrorRef *);
extern CFStringRef kSecCodeSignerIdentity;

static void check(OSStatus status) {
    if (status != errSecSuccess) {
        NSLog(@"Theia signing failed (%d) %@", status, SecCopyErrorMessageString(status, NULL));
        exit(1);
    }
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 3) return 2;
        NSData *data = [NSData dataWithContentsOfFile:@(argv[1])];
        if (!data) return 1;
        NSString *password = [@(argv[1]).lastPathComponent isEqualToString:@"Redline.p12"] ? @"Redline" : @"Theia";
        NSDictionary *options = @{(id)kSecImportToMemoryOnly: @YES,
                                  (id)kSecImportExportPassphrase: password};
        CFArrayRef items = NULL;
        check(SecPKCS12Import((CFDataRef)data, (CFDictionaryRef)options, &items));
        id identity = [(__bridge NSArray *)items firstObject][(id)kSecImportItemIdentity];
        if (!identity) return 1;
        CFTypeRef signer = NULL;
        NSDictionary *settings = @{(id)kSecCodeSignerIdentity: identity};
        check(SecCodeSignerCreate((CFDictionaryRef)settings, 0, &signer));
        SecStaticCodeRef code = NULL;
        NSURL *app = [NSURL fileURLWithPath:@(argv[2])];
        check(SecStaticCodeCreateWithPath((CFURLRef)app, 0, &code));
        CFErrorRef error = NULL;
        OSStatus result = SecCodeSignerAddSignatureWithErrors(signer, code, 0, &error);
        if (error) NSLog(@"%@", error);
        check(result);
    }
    return 0;
}
