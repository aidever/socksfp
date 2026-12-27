// Local release smoke test against a new isolated data directory.
import { chromium } from 'playwright-core'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { createServer } from 'node:net'
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
const binary = resolve(process.env.SOCKSFP_BIN || 'target/debug/socksfp')
const dir = await mkdtemp(tmpdir() + '/socksfp-check-')
async function free() {
  const s = createServer()
  s.listen(0, '127.0.0.1')
  await once(s, 'listening')
  const p = s.address().port
  s.close()
  return '127.0.0.1:' + p
}
const admin = await free()
const listener = await free()
const url = 'http://' + admin
await writeFile(dir + '/config.toml', 'admin = "' + admin + '"\nlisten = ["' + listener + '"]\n')
const child = spawn(binary, ['--config', dir + '/config.toml', '--data', dir, 'serve'], { stdio: 'inherit' })
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || '/usr/bin/chromium',
  args: process.getuid() === 0 ? ['--no-sandbox'] : [],
})
const page = await browser.newPage()
const errors = []
page.on('pageerror', (e) => errors.push(e.message))
const button = (name, root = page) => root.getByRole('button', { name, exact: true })
page.setDefaultTimeout(9000)
try {
  const token = (await readFile(dir + '/admin.token', 'utf8')).trim()
  const headers = { Authorization: 'Bearer ' + token }
  const query = async (path) => await (await fetch(url + '/api/v1/' + path, { headers })).json()
  const health = await query('system/health')
  assert.equal(health.demo, false)
  await page.goto(url)
  await page.getByLabel('管理令牌').fill(token)
  await button('登录').click()
  await page.getByText('先添加第一个出口').waitFor()
  const sheet = page.locator('.sheet')
  if (health.addresses.length) {
    await button('添加出口').click()
    await sheet.getByLabel('出口名称').fill('初次配置')
    await button('添加出口', sheet).click()
    await button('创建订阅').click()
    await sheet.getByLabel('用户名称').fill('验收用户')
    await button('创建订阅', sheet).click()
    await sheet.locator('.account').first().waitFor()
    assert.equal(await sheet.locator('.account').count(), 4)
    await button('关闭', sheet).click()
    const expires_at = 2019686477
    const response = await fetch(url + '/api/v1/subscriptions/1', {
      method: 'PATCH',
      headers: { ...headers, 'content-type': 'application/json' },
      body: JSON.stringify({ expires_at }),
    })
    assert.equal(response.status, 200)
    await page.reload()
    await page.locator('aside a[href="#subscriptions"]').click()
    await button('详情').click()
    await button('编辑', sheet).click()
    await sheet.getByLabel('备注（选填）').fill('保留到期秒数')
    await button('保存更改', sheet).click()
    await sheet.locator('.account').first().waitFor()
    const read = await query('subscriptions/1')
    assert.equal(read.expires_at, expires_at)
    assert.equal(read.note, '保留到期秒数')
    await button('关闭', sheet).click()
    console.log('New egress, subscription, secret count and exact expiry OK')
  }
  await page.locator('.identity').click()
  await button('退出登录').click()
  await page.reload()
  await page.getByLabel('管理令牌').waitFor()
  assert.deepEqual(errors, [])
  console.log('Login and sign-out OK')
} finally {
  await browser.close()
  if (child.exitCode === null) {
    const done = once(child, 'exit')
    child.kill()
    const [code] = await done
    assert.equal(code, 0)
  }
  await rm(dir, { recursive: true })
}
