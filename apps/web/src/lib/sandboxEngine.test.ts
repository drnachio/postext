import { describe, expect, it } from "vitest";
import { sandboxEngine } from "./sandboxEngine";

describe("sandboxEngine", () => {
  it("asks for the native engine only by its option and with an address", () => {
    expect(sandboxEngine("?engine=native", "/session.wasm")).toEqual({ engine: "native", sessionWasmUrl: "/session.wasm" });
    expect(sandboxEngine("?engine=native", undefined)).toEqual({});
    expect(sandboxEngine("?engine=native", "")).toEqual({});
    expect(sandboxEngine("?measure=canvas", "/session.wasm")).toEqual({});
    expect(sandboxEngine("", "/session.wasm")).toEqual({});
  });
});
