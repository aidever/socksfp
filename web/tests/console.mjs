// Run against a fresh, explicitly enabled demo node only.
import { chromium } from 'playwright-core'
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { mkdir } from 'node:fs/promises'
const require = createRequire(import.meta.url)
const base = process.env.ORIGIN || 'http://127.0.0.1:9080'
const dir = process.env.SCREENSHOTS || '/tmp/socksfp-screens'
await mkdir(dir, { recursive: true })
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || '/usr/bin/chromium',
  args: process.getuid() === 0 ? ['--no-sandbox'] : [],
})
const page = await browser.newPage({
  viewport: { width: 1440, height: 1060 },
  reducedMotion: 'reduce',
  locale: 'zh-CN',
})
const errors = []
page.on('pageerror', (e) => errors.push(e.message))
page.on('console', (msg) => {
  if (msg.type() === 'error') errors.push(msg.text().slice(0, 200))
})
page.setDefaultTimeout(10000)
const button = (name, at = page) => at.getByRole('button', { name, exact: true })
const modal = page.locator('dialog.sheet')
const action = (name) => button(name, modal).click()
const field = (label) => modal.getByLabel(label, { exact: true })
const snap = (name) => page.screenshot({ path: dir + '/' + name + '.png' })
async function visit(p) {
  await page.locator('aside a[href="#' + p + '"]').click()
  await page.waitForURL('**/#' + p)
  await page.waitForTimeout(100)
}
async function check(name) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)
  assert(!overflow, 'page overflow ' + name)
  const bad = await page.evaluate(async () => {
    const { violations } = await axe.run({
      runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21aa'] },
    })
    return violations.map((v) => [v.id, v.nodes[0].target, v.nodes[0].failureSummary])
  })
  if (bad.length) errors.push([name, bad])
}
try {
  assert((await (await page.request.get(base + '/mode.json')).json()).demo, 'Expect an isolated demo server')
  await page.addInitScript({ content: require('axe-core').source })
  await page.goto(base)
  await page.locator('.metrics').waitFor()
  assert.match(await page.locator('.legend').innerText(), /iOS \/ macOS/)
  await snap('overview')
  await page.setViewportSize({ width: 390, height: 844 })
  await page.screenshot({ path: dir + '/mobile.png', fullPage: true })
  await page.setViewportSize({ width: 1440, height: 1060 })
  await check('overview')
  await button('7 天').click()
  assert.equal(await button('7 天').getAttribute('aria-pressed'), 'true')
  await button('24 小时').click()
  await button('折叠或展开侧栏').click()
  await button('折叠或展开侧栏').click()
  await page.keyboard.press('Control+k')
  await field('全局搜索').fill('212')
  await page.keyboard.press('Escape')
  await modal.waitFor({ state: 'detached' })
  for (const p of ['egresses', 'users', 'traffic', 'connections', 'developer', 'settings', 'subscriptions']) {
    await visit(p)
    await check(p)
    await snap(p)
  }
  const name = '验收订阅' + Date.now()
  await button('创建订阅').click()
  await modal.waitFor()
  await snap('new')
  await check('new')
  await action('新建用户')
  await field('用户名称').fill('验收账号')
  await field('订阅名称').fill(name)
  await field('流量额度 (GB)').fill('12')
  await field('到期时间（UTC，留空为永久）').fill('2030-01-23T17:30')
  await page.keyboard.press('Escape')
  await action('继续编辑')
  assert.equal(await field('订阅名称').inputValue(), name)
  await action('创建订阅')
  await modal.locator('.account').first().waitFor()
  assert.equal(await modal.locator('.account').count(), 4)
  assert.match(await modal.innerText(), /iOS \/ macOS/)
  await snap('detail')
  await check('detail')
  await action('查看凭据')
  await modal.locator('.account code:nth-of-type(2)').first().waitFor()
  const first = await modal.locator('.account code:nth-of-type(2)').first().innerText()
  await button('重置密码', modal).first().click()
  await action('重置密码')
  await action('查看凭据')
  await modal.locator('.account code:nth-of-type(2)').first().waitFor()
  assert.notEqual(first, await modal.locator('.account code:nth-of-type(2)').first().innerText())
  await action('加量')
  await action('确认加量')
  await modal.getByText(/22 GB/).waitFor()
  await action('续期')
  await action('确认续期')
  await modal.getByText(/2030-02-22/).waitFor()
  await action('暂停')
  await action('暂停订阅')
  await action('恢复')
  await button('暂停', modal).waitFor()
  await action('换出口')
  await action('确认更换')
  await action('更换出口')
  await button('换出口', modal).waitFor()
  await action('编辑')
  await field('备注（选填）').fill('核对完成')
  await action('保存更改')
  await action('关闭')
  await page.getByLabel('筛选记录').fill(name)
  await button('详情').click()
  await action('释放订阅')
  await action('释放订阅')
  await modal.locator('.badge').getByText('已释放').waitFor()
  await action('关闭')
  await visit('developer')
  await button('创建API 密钥').click()
  await field('API 密钥名称').fill('测试密钥')
  await action('创建API 密钥')
  await action('已保存')
  await button('吊销').first().click()
  await action('吊销密钥')
  await button('导入订单').click()
  await field('订单 JSON').fill(
    JSON.stringify({
      orders: [
        {
          name: '批量迁入',
          user: { name: '迁入用户' },
          pool: '北美',
          mode: 'shared',
          carry_bytes: 1800000000,
        },
      ],
    }),
  )
  await action('预检分配')
  await modal.getByText(/迁入用量 1.8 GB/).waitFor()
  await action('导入 1 份订阅')
  await modal.waitFor({ state: 'detached' })
  await visit('subscriptions')
  await button('批量迁入').click()
  await modal.getByText('其中迁入').waitFor()
  await action('关闭')
  await visit('egresses')
  await button('添加出口').click()
  await field('出口名称').fill(name)
  await field('本地 IP').fill('192.0.2.' + Math.floor(60 + Math.random() * 170))
  await action('添加出口')
  await page.getByRole('rowheader', { name: new RegExp(name) }).waitFor()
  await button('编辑').first().click()
  await action('删除')
  await action('删除出口')
  await modal.waitFor({ state: 'detached' })
  await visit('overview')
  for (const width of [1024, 390, 320]) {
    await page.setViewportSize({ width, height: 844 })
    await snap('overview-' + width)
    await check('overview-' + width)
    if (width < 800) {
      await button('打开菜单').click()
      await page.locator('dialog.sidebar a[href="#subscriptions"]').click()
      await snap('subscriptions-' + width)
      await button('详情').first().click()
      await snap('detail-' + width)
      await check('detail-' + width)
      await action('关闭')
      await button('打开菜单').click()
      await page.locator('dialog.sidebar a[href="#overview"]').click()
    }
  }
  assert.deepEqual(errors, [])
  console.log('Browser workflow and axe checks passed')
} catch (e) {
  await snap('failure')
  console.error(JSON.stringify(errors, null, 1).slice(0, 2900))
  throw e
} finally {
  await browser.close()
}
