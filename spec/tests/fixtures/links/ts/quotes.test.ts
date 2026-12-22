it("double quotes", () => {});
it('single quotes', () => {});
it(`template quotes`, () => {});
it.skip("skipped case", () => {});
describe.only("focused case", () => {});
describe.skip("skipped describe", () => {});
it(`has ${1} substitution`, () => {});
it.each([1, 2])("from each", () => {});
test.each([
  "row",
])("from multiline each", () => {});
const label = "it(\"quoted call\")";
