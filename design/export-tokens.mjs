import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const design = fileURLToPath(new URL('./Theia.fig', import.meta.url))
const cli = fileURLToPath(new URL('../node_modules/@open-pencil/cli/bin/openpencil.js', import.meta.url))
const sheet = execFileSync(process.execPath, [cli, 'tokens', design, '--format', 'css'], { encoding: 'utf8' })

// Only expose variables that the application uses. Reject a missing, duplicated
// or mistyped token before replacing the previous theme.
const colors = ['bg', 'panel', 'ink', 'muted', 'accent', 'line', 'soft', 'danger', 'gold']
const sizes = ['radius', 'sidebar-width', 'toolbar-gap', 'control-height', 'body-size']
const slots = [...colors, ...sizes].map(name => {
  const variable = colors.includes(name) ? 'color-' + name : name
  const lines = [...sheet.matchAll(new RegExp('^\\s*--' + variable + ':\\s*([^;]+);', 'gm'))]
  const value = lines[0]?.[1].trim()
  const valid = colors.includes(name) ? /^#[0-9a-f]{6}$/i : /^\d+(?:\.\d+)?px$/
  if (lines.length !== 1 || !valid.test(value)) {
    throw new Error('Expected exactly one opaque color or pixel size for ' + variable + ' in Theia.fig')
  }
  const id = name.replaceAll('-', '_').toUpperCase()
  if (colors.includes(name)) return 'pub const ' + id + ': &str = "' + value.toLowerCase() + '";'
  return 'pub const ' + id + ': f32 = ' + Number.parseFloat(value).toFixed(2) + ';'
})
const query = `return figma.currentPage.findAll(n => n.type === 'TEXT' && n.name.startsWith('label:'))
  .map(n => [n.name.slice(6), n.characters])`
const entries = JSON.parse(execFileSync(process.execPath, [
  cli, 'eval', design, '--code', query, '--json'
], { encoding: 'utf8' }))
for (const id of ['start', 'new', 'export', 'notes', 'images', 'feedback']) {
  const matches = entries.filter(([key]) => key === id)
  const value = matches[0]?.[1].trim()
  if (matches.length !== 1 || !value || /[\x00-\x1f]/.test(value)) throw Error('Invalid label:' + id)
  slots.push('pub const ' + id.toUpperCase() + ': &str = ' + JSON.stringify(value) + ';')
}
const contents = '// Generated from design/Theia.fig by npm run design:sync\n' + slots.join('\n') + '\n'
const output = new URL('../src/theme.rs', import.meta.url)
if (process.argv.includes('--check')) {
  if (contents !== readFileSync(output, 'utf8')) throw Error('Run npm run design:sync')
} else writeFileSync(output, contents)
