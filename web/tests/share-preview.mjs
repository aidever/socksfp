// Generate the two social images from the actual docs, without a running server.
import { chromium } from 'playwright-core'
import { fileURLToPath } from 'node:url'
const docs = new URL('../../docs/', import.meta.url)
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || '/usr/bin/chromium',
  args: process.getuid() === 0 ? ['--no-sandbox'] : [],
})
try {
  const page = await browser.newPage({ viewport: { width: 1200, height: 630 } })
  const base = 'https://aidever.github.io/socksfp/'
  await page.route('**/*', async (route) => {
    const path = route.request().url().slice(base.length)
    await route.fulfill({
      path: fileURLToPath(new URL(path + (path === '' || path.endsWith('/') ? 'index.html' : ''), docs)),
    })
  })
  for (const lang of ['zh', 'en']) {
    await page.goto(base + (lang === 'en' ? 'en/' : ''))
    await page.evaluate(() => {
      const brand = document.querySelector('.brand')
      const title = document.querySelector('h1')
      const rows = document.querySelectorAll('.profile')
      const head = document.querySelector('.preview-head b')
      const choices = document.querySelectorAll('.choices span')
      const current = document.documentElement.lang === 'en'
      document.body.replaceChildren(brand, title, head, ...rows)
      for (const [i, row] of rows.entries()) {
        const data = row.querySelectorAll('dd')
        const values = document.createElement('code')
        values.textContent = 'TTL ' + data[0].textContent + '  /  WS ' + data[1].textContent
        row.replaceChildren(choices[i], values, row.querySelector('.sequence'))
      }
      brand.append('  /  SOCKS5')
      title.replaceChildren(
        ...[...title.childNodes].map((node) =>
          node.nodeName === 'BR' ? document.createTextNode(' ') : node,
        ),
      )
      if (current) title.textContent = 'One IP. Four TCP fingerprint profiles.'
    })
    await page.addStyleTag({
      content: `
      body{background:var(--terminal);color:var(--panel-text);padding:46px 66px;box-sizing:border-box;height:630px}
      .brand{text-decoration:none;color:var(--panel-text);font-size:30px;letter-spacing:-.6px}
      .brand img{width:43px;height:43px}
      h1,:lang(zh-CN) h1{font-size:54px;line-height:1.3;letter-spacing:-.035em;margin:27px 0 34px}
      :lang(zh-CN) h1{font-size:62px}
      b{color:var(--label);font-size:19px;font-weight:500}
      .profile{display:grid;grid-template-columns:210px 252px 1fr;align-items:center;visibility:visible!important;height:74px;border-top:1px solid var(--line);font-size:23px;font-weight:550}
      b+.profile{margin-top:10px}
      .profile code{font-size:20px;color:var(--lime);white-space:pre}
      .sequence{gap:6px}
      .sequence span{font-size:17px;white-space:nowrap}
    `,
    })
    await page.screenshot({ path: fileURLToPath(new URL('assets/profiles-' + lang + '.png', docs)) })
  }
} finally {
  await browser.close()
}
