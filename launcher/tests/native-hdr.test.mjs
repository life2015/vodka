import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { launcherScript, statements } from './launcher-source.mjs'
import { setLanguage, t } from '../src/i18n.ts'
import {
  fovSlider, friendlyDescriptions, graphicsTabFields, hdrFineFields, hdrSliderFields,
  isBinarySwitchDef, percentageKeys, segmentedTitleControls, titleSwitchOff,
} from '../src/controls.ts'

registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith('./locales/') && !specifier.endsWith('.ts') ? specifier + '.ts' : specifier, context)
  },
})
globalThis.document = { documentElement: { lang: '', dir: '' } }

function fixture() {
  const selected = new Set(['renderTitleSettingRow', 'displayChoice', 'formatChoiceLabel',
    'formatSliderReadout', 'settingValue', 'isTitleModified', 'getFieldDimState', 'renderSection', 'fields'])
  const source = statements.filter(node =>
    (ts.isFunctionDeclaration(node) && selected.has(node.name?.text)) ||
    (ts.isVariableStatement(node) && node.declarationList.declarations.some(d => d.name.getText() === 'TITLE_CASE')))
  const app = {
    config: { launch: {} }, values: { hdr: 'on', hdr_tonemap: 'renodx', hdr_game_nits: '203' },
    pendingSettingWrites: {}, definitions: new Map(), isNvidiaGpu: () => true,
    fovSlider, friendlyDescriptions, hdrFineFields, hdrSliderFields, isBinarySwitchDef, percentageKeys,
    segmentedTitleControls, titleSwitchOff, icons: { chevron: '', revert: '' }, t, tx: t, esc: s => s,
    document: { querySelector: () => null }, renderFieldByKey: key => '[' + key + ']',
  }
  runInNewContext(launcherScript(source.map(n => n.getText().replace(/^export /, '')).join('\n')), app)
  return app
}

test('the HDR curve picker renders the runtime choices and preserves their INI values', async () => {
  const runtime = readFileSync(new URL('../../crates/larp-game/src/settings.rs', import.meta.url), 'utf8')
  const curves = runtime.match(/const HDR_CURVES:[\s\S]*?= &\[([\s\S]+?)\];/)[1]
  const choices = [...curves.matchAll(/c\("([^"]+)",/g)].map(m => m[1])
  const app = fixture()
  const curve = { key: 'hdr_tonemap', label: 'HDR tone mapper', choices, defaultDetail: 'off' }
  const paper = { key: 'hdr_game_nits', label: 'HDR scene white', choices: ['150', '203', '300'], defaultDetail: '203' }
  app.definitions.set(curve.key, curve)
  app.definitions.set(paper.key, paper)
  for (const lang of ['en', 'zh-CN']) {
    await setLanguage(lang, null)
    assert.ok(app.renderTitleSettingRow(curve).includes('value="renodx" selected>RenoDX</option>'))
    app.pendingSettingWrites.hdr_tonemap = 'psychov-22'
    assert.ok(app.renderTitleSettingRow(curve).includes('value="psychov-22" selected>PsychoV-22</option>'))
    assert.ok(app.renderTitleSettingRow(paper).includes(t('{0} nits', '203')))
    app.pendingSettingWrites.hdr_tonemap = 'off'
    assert.match(app.renderTitleSettingRow(paper), /is-dimmed/)
    assert.doesNotMatch(app.renderTitleSettingRow(curve), /is-dimmed/)
    app.pendingSettingWrites.hdr = 'default'
    assert.match(app.renderTitleSettingRow(curve), /is-dimmed/)
    app.pendingSettingWrites = {}
  }
})

test('HDR fine tuning preserves its disclosure and search never hides matching rows', () => {
  const app = fixture()
  const section = { id: 'graphics', keys: graphicsTabFields }
  const collapsed = app.renderSection(section, false)
  assert.match(collapsed, /<details class="hdr-fine">/)
  for (const k of graphicsTabFields) assert.equal(collapsed.split('[' + k + ']').length, 2, k)
  assert.ok(collapsed.indexOf('[hdr_game_nits]') < collapsed.indexOf('<details'))
  assert.ok(collapsed.indexOf('</details>') < collapsed.indexOf('[resolution]'))
  app.document.querySelector = () => ({ open: true })
  assert.match(app.renderSection(section, false), /<details class="hdr-fine" open>/)
  const found = app.renderSection({ id: 'graphics', keys: ['hdr_shadows'] }, true)
  assert.ok(found.includes('[hdr_shadows]'))
  assert.doesNotMatch(found, /<details|hdr_contrast/)
})
