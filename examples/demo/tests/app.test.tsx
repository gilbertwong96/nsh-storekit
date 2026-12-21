import { open, test } from "nsh/test";

const WINDOW = { width: 700, height: 900 };

test("the demo lists products and unlocks a purchase after the fake store answers", async () => {
  const app = await open("../App.tsx", WINDOW);
  await app.waitFor("text:nsh-storekit demo");
  await app.waitFor("id:product-pro_unlock");
  await app.waitFor("id:product-coins_100");
  await app.waitFor("id:product-pro_monthly");
  await app.waitFor("text:ready");

  await app.press("id:buy-pro_unlock");
  await app.waitFor("text:buying pro_unlock");
  await app.waitFor("id:answer");
  await app.press("id:answer");
  await app.waitFor("text:bought pro_unlock");
  await app.waitFor("text:entitlement pro_unlock");
});
