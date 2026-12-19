import re, asyncio, sys
from playwright.async_api import async_playwright
svg = open('./public/logo.svg', encoding='utf-8').read()
svg = svg.replace('width="64" height="64"', 'width="1024" height="1024"', 1)
html = '<html><body style="margin:0;background:transparent">' + svg + '</body></html>'
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path='/usr/bin/google-chrome', args=['--no-sandbox'])
        pg = await b.new_page(viewport={'width':1024,'height':1024})
        await pg.set_content(html)
        await pg.screenshot(path='./app-icon.png', omit_background=True, clip={'x':0,'y':0,'width':1024,'height':1024})
        await b.close()
asyncio.run(main())
