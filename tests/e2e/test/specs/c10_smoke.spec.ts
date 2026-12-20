import { browser, expect } from "@wdio/globals";

// C-10: smoke test of the release desktop executable.
describe("c10_smoke", () => {
  it("shows the Colmena title and version, then closes the app", async () => {
    await browser.waitUntil(
      async () => (await browser.getTitle()) === "Colmena",
      {
        timeout: 30_000,
        timeoutMsg: "Expected the document title to be Colmena",
      },
    );
    await expect(browser).toHaveTitle("Colmena");

    const heading = $("h1");
    await browser.waitUntil(
      async () => {
        if (!(await heading.isDisplayed())) return false;
        return /^Colmena v\d+\.\d+\.\d+[-+0-9A-Za-z.]*$/.test((await heading.getText()).trim());
      },
      {
        timeout: 30_000,
        timeoutMsg: "Expected a visible heading with Colmena v<version>",
      },
    );
    await expect(heading).toBeDisplayed();
    await expect(heading).toHaveText(/^Colmena v\d+\.\d+\.\d+[-+0-9A-Za-z.]*$/);

    await browser.deleteSession();
  });
});
