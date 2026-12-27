// Check direct HTML navigation without a running server or client-side JS.
import { chromium } from 'playwright-core'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
const docs = new URL('../../docs/', import.meta.url)
const base = 'https://aidever.github.io/socksfp/'
const sitemap = await readFile(new URL('sitemap.xml', docs), 'utf8')
const urls = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1])
const index = await readFile(new URL('llms.txt', docs), 'utf8')
assert.equal(urls.length, 8)
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || '/usr/bin/chromium',
  args: process.getuid() === 0 ? ['--no-sandbox'] : [],
})
try {
  const page = await browser.newPage({ javaScriptEnabled: false })
  await page.route('**/*', async (route) => {
    const url = route.request().url()
    assert(url.startsWith(base), url)
    const path = url.slice(base.length) + (url.endsWith('/') ? 'index.html' : '')
    await route.fulfill({ path: fileURLToPath(new URL(path, docs)) })
  })
  const titles = new Set()
  for (const url of urls) {
    await page.goto(url)
    assert(index.includes(url))
    titles.add(await page.title())
    if ([base, base + 'en/'].includes(url)) {
      for (const key of ['apple', 'android', 'linux', 'windows']) {
        await page.locator('input[value="' + key + '"]').check()
        const visible = page.locator('.profile:visible')
        assert.equal(await visible.count(), 1)
        assert.equal(await visible.locator('code').innerText(), 'demo-' + key)
        assert.match(await page.locator('.preview-head').innerText(), /203\.0\.113\.8/)
      }
      assert.match(await page.locator('.choices').innerText(), /iOS \/ macOS/)
    }
    const attr = (sel, key = 'content') => page.locator(sel).getAttribute(key)
    assert.equal(await attr('link[rel="canonical"]', 'href'), url)
    assert.equal(await attr('meta[property="og:url"]'), url)
    assert.equal(await page.locator('h1').count(), 1)
    assert((await page.locator('main').innerText()).length > 290)
    assert((await attr('meta[name="description"]')).length > 35)
    const json = JSON.parse(await page.locator('script[type="application/ld+json"]').textContent())
    assert.equal(json['@graph'][1].url, url)
    for (const link of await page.locator('a,link[hreflang]').all()) {
      const ref = await link.getAttribute('href')
      if (ref.startsWith(base)) assert(urls.includes(ref) || /\.(png|xml|txt|json)$/.test(ref), ref)
    }
    for (const width of [1440, 1024, 390, 320]) {
      await page.setViewportSize({ width, height: 900 })
      const sizes = await page.evaluate(() => [document.documentElement.scrollWidth, window.innerWidth])
      assert(sizes[0] <= sizes[1], url + ' ' + sizes)
      if (process.env.SITE_PREVIEW && [1440, 390].includes(width)) {
        await page.screenshot({
          path:
            process.env.SITE_PREVIEW +
            '/' +
            (url.slice(base.length).replaceAll('/', '_') || 'home_') +
            width +
            '.png',
        })
      }
    }
    console.log('OK', url)
  }
  assert.equal(titles.size, urls.length)
} finally {
  await browser.close()
}
