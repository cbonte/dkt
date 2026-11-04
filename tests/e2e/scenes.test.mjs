// Browser tests of the scenes player, on the scenes example page of the site.
// Run them with scripts/e2e.sh, which builds the site and serves it.
import test from "node:test";
import assert from "node:assert/strict";
import { chromium } from "playwright-core";

const BASE = process.env.DKT_E2E_URL;
const PAGE = `${BASE}/widgets/scenes-example/`;
const executablePath = process.env.DKT_CHROME || undefined;

let browser;
test.before(async () => {
  assert.ok(BASE, "DKT_E2E_URL names the site that scripts/e2e.sh serves");
  browser = await chromium.launch({ executablePath, args: ["--no-sandbox", "--autoplay-policy=no-user-gesture-required"] });
});
test.after(async () => { await browser?.close(); });

// A page with the player, whose blocks wait `autonext` seconds before the next scene.
async function open({ width = 1280, autonext = 2, query = "" } = {}) {
  const page = await browser.newPage({ viewport: { width, height: 1000 } });
  await page.route(PAGE + "**", async route => {
    const response = await route.fetch();
    if (!(response.headers()["content-type"] || "").includes("text/html")) return route.fulfill({ response });
    const body = (await response.text()).replaceAll('"scenes":[', `"autonext":${autonext},"scenes":[`);
    await route.fulfill({ response, body });
  });
  await page.goto(PAGE + query);
  await page.locator(".dkt-scenes").first().waitFor();
  return page;
}

const state = page => page.locator(".dkt-scenes").first().getAttribute("data-state");
const current = async page => {
  const dot = page.locator(".dkt-scenes").first().locator(".dkt-dots [aria-current]");
  return (await dot.count()) ? Number(await dot.getAttribute("data-step")) + 1 : 0;
};
const root = page => page.locator(".dkt-scenes").first();
const mode = (page, i) => root(page).locator(".dkt-modes button").nth(i);
const done = page => page.waitForFunction(() => document.querySelector(".dkt-scenes").dataset.state === "done", null, { timeout: 90000 });

test("a scene plays to its end and offers the next one", async () => {
  const page = await open({ autonext: 0 });
  await mode(page, 0).click();
  await done(page);
  const card = root(page).locator(".dkt-end");
  await card.waitFor({ state: "visible" });
  assert.match(await card.locator(".dkt-end-title").textContent(), /up next/i);
  assert.ok(await card.locator('[data-end="go"]').isVisible());
  await page.close();
});

test("the next scene starts by itself after the delay", async () => {
  const page = await open({ autonext: 2 });
  await mode(page, 0).click();
  await done(page);
  const first = await root(page).locator('.dkt-modes [aria-pressed="true"]').getAttribute("data-scene");
  await page.waitForFunction(first => document.querySelector('.dkt-modes [aria-pressed="true"]').dataset.scene !== first, first, { timeout: 8000 });
  assert.equal(await state(page), "play");
  await page.close();
});

test("Stay here keeps the next scene from starting", async () => {
  const page = await open({ autonext: 3 });
  await mode(page, 0).click();
  await done(page);
  const here = await root(page).locator('.dkt-modes [aria-pressed="true"]').getAttribute("data-scene");
  await root(page).locator('[data-end="stay"]').click();
  await page.waitForTimeout(5000);
  assert.equal(await root(page).locator('.dkt-modes [aria-pressed="true"]').getAttribute("data-scene"), here);
  assert.equal(await state(page), "done");
  await page.close();
});

test("the last scene says Finished, once", async () => {
  const keys = await (async () => {
    const page = await open();
    const all = await root(page).locator(".dkt-modes button").evaluateAll(b => b.map(x => x.dataset.scene));
    await page.close();
    return all;
  })();
  const page = await open({ query: `?scenes=${keys[0]}` });
  await root(page).locator(".dkt-play").click();
  await done(page);
  assert.match(await root(page).locator(".dkt-end-title").textContent(), /finished/i);
  assert.equal(await root(page).locator('[data-end="go"]').count(), 0);
  await page.close();
});

test("a step chosen while the scene plays goes on playing from that step", async () => {
  const page = await open();
  await mode(page, 0).click();
  await page.waitForTimeout(800);
  await root(page).locator(".dkt-dots button").nth(1).click();
  await page.waitForTimeout(500);
  assert.equal(await current(page), 2);
  assert.equal(await root(page).evaluate(e => e.classList.contains("paused")), false);
  assert.equal(await state(page), "play");
  await page.close();
});

test("a click on the figure pauses the scene and a second click resumes it at the same step", async () => {
  const page = await open();
  await mode(page, 0).click();
  await page.waitForFunction(() => document.querySelector(".dkt-dots [aria-current]"), null, { timeout: 20000 });
  await root(page).locator(".dkt-scroll svg").first().dispatchEvent("click");
  await page.waitForTimeout(300);
  assert.equal(await root(page).evaluate(e => e.classList.contains("paused")), true);
  const at = await current(page);
  await page.waitForTimeout(1500);
  assert.equal(await current(page), at, "the step stands still while paused");
  await root(page).locator(".dkt-scroll svg").first().dispatchEvent("click");
  await page.waitForTimeout(300);
  assert.equal(await root(page).evaluate(e => e.classList.contains("paused")), false);
  assert.equal(await current(page), at, "it resumes at the same step, not at the first");
  await page.close();
});

test("the player fits a phone: no horizontal scroll, the steps are a rail", async () => {
  const page = await open({ width: 390 });
  await mode(page, 0).click();
  await page.waitForTimeout(500);
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  assert.ok(overflow <= 1, `the page scrolls sideways by ${overflow}px`);
  const rail = await root(page).locator(".dkt-rail").boundingBox();
  assert.ok(rail && rail.width > 100, "the step rail has room");
  await page.close();
});
