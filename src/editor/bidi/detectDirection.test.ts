import { describe, expect, it } from "vitest";
import { detectDirection, findFirstStrongDirection } from "./detectDirection";

describe("UAX #9 first-strong direction detection", () => {
  it("detects RTL after leading neutral digits and punctuation", () => {
    expect(detectDirection("1. سلام دنیا")).toBe("rtl");
    expect(detectDirection("۱۲۳ - متن فارسی")).toBe("rtl");
    expect(detectDirection("«نرم‌افزار Kaghaz»")).toBe("rtl");
  });

  it("detects LTR after leading neutral digits and punctuation", () => {
    expect(detectDirection("2026 - Project Kaghaz")).toBe("ltr");
    expect(detectDirection("۱۲۳ - Project Kaghaz")).toBe("ltr");
    expect(detectDirection("(v0.1) Kaghaz Editor")).toBe("ltr");
  });

  it("ignores ZWNJ (U+200C) and ZWJ (U+200D) before strong characters", () => {
    expect(detectDirection("\u200c\u200dمی‌روم")).toBe("rtl");
    expect(detectDirection("\u200c\u200dHello")).toBe("ltr");
  });

  it("honors explicit directional marks RLM (U+200F), ALM (U+061C), LRM (U+200E)", () => {
    expect(detectDirection("\u200f123 Hello")).toBe("rtl");
    expect(detectDirection("\u061c123 Hello")).toBe("rtl");
    expect(detectDirection("\u200e123 سلام")).toBe("ltr");
  });

  it("supports Greek, Cyrillic, Hebrew, and Arabic Presentation Forms", () => {
    expect(detectDirection("Привет мир")).toBe("ltr");
    expect(detectDirection("Ελληνικά")).toBe("ltr");
    expect(detectDirection("שלום עולם")).toBe("rtl");
    expect(detectDirection("\uFB50\uFE8D")).toBe("rtl");
  });

  it("returns null or fallback when text has only neutral characters", () => {
    expect(findFirstStrongDirection("123... --- !?")).toBeNull();
    expect(findFirstStrongDirection("   \t\u200c")).toBeNull();
    expect(detectDirection("123...", "ltr")).toBe("ltr");
    expect(detectDirection("123...", "rtl")).toBe("rtl");
  });
});
