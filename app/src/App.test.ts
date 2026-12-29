import { flushSync, mount, unmount } from "svelte";
import { expect, test } from "vitest";
import App from "./App.svelte";

test("the page mounts and shows nothing", () => {
  const target = document.createElement("div");

  const app = mount(App, { target });
  flushSync();

  expect(target.children).toHaveLength(0);
  expect(target.textContent).toBe("");
  unmount(app);
});
