// Browser tests of the slides player, on the slides example page of the site.
import test from "node:test";
import assert from "node:assert/strict";
import { chromium } from "playwright-core";

const BASE = process.env.DKT_E2E_URL;
const PAGE = `${BASE}/widgets/slides-example/`;

let browser;
test.before(async () => {
  assert.ok(BASE, "DKT_E2E_URL names the site that scripts/e2e.sh serves");
  browser = await chromium.launch({ executablePath: process.env.DKT_CHROME || undefined, args: ["--no-sandbox"] });
});
test.after(async () => { await browser?.close(); });

test("the presenter window follows the slide and drives it", async () => {
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
  const page = await context.newPage();
  await page.goto(PAGE);
  await page.locator(".dkt-slides-open").first().click();
  await page.waitForFunction(() => document.querySelector(".dkt-slides").classList.contains("dkt-presenting"));
  const [popup] = await Promise.all([page.waitForEvent("popup"), page.keyboard.press("s")]);
  await popup.waitForFunction(() => /^1 \/ \d+$/.test(document.getElementById("at").textContent));
  const count = Number((await popup.locator("#at").textContent()).split("/")[1]);
  assert.ok(count > 1);
  assert.ok((await popup.locator("#title").textContent()).length > 0, "the popup names the slide");
  assert.ok((await popup.locator("#next").textContent()).length > 0, "the popup names the next slide");
  await popup.locator("#nextb").click();
  await popup.waitForFunction(() => document.getElementById("at").textContent.startsWith("2 /"));
  await page.waitForFunction(() => document.querySelector(".dkt-slides-count").textContent.startsWith("2 /"));
  await context.close();
});
