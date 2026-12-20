import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { hostOwnsLetters } from "../src/ui/hostKeys.ts";

// the classes as the code that sets them spells them: the plugin page (pluginState.ts) and the
// Linux editor's browser shim (browser.rs)
const pluginPage = readFileSync("src/ui/pluginState.ts", "utf8").match(/classList\.add\("([^"]+)"\)/)![1];
const inBrowser = readFileSync("crates/chimera-plugin/src/browser.rs", "utf8").match(/classList\.add\('([^']+)'\)/)![1];
const classes = (...names: string[]) => ({ contains: (n: string) => names.includes(n) });

test("the host owns the letters only in a plugin window on macOS", () => {
  expect([pluginPage, inBrowser]).toEqual(["plugin-page", "in-browser"]);
  // the website, on every platform: the page plays letters
  for (const platform of ["MacIntel", "Win32", "Linux x86_64", "iPhone"]) expect(hostOwnsLetters(classes(), platform)).toBe(false);
  // macOS's WKWebView in a host's window: the host's (Live's computer MIDI keyboard)
  expect(hostOwnsLetters(classes(pluginPage), "MacIntel")).toBe(true);
  // Windows' WebView2 hands the host no keys: the page's letters are the only ones
  expect(hostOwnsLetters(classes(pluginPage), "Win32")).toBe(false);
  // Linux: the editor is a page in the user's browser, which the host never hears
  expect(hostOwnsLetters(classes(pluginPage, inBrowser), "Linux x86_64")).toBe(false);
});
