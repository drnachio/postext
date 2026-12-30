import type { PostextSandboxProps } from "postext-sandbox";

/** The layout engine the Sandbox page asks for (#2805): the native one with
 *  `?engine=native`, on a site that has the address of its module
 *  (NEXT_PUBLIC_SESSION_WASM_URL). Without the address there is no option,
 *  and the TypeScript engine lays out as always. */
export function sandboxEngine(
  search: string,
  sessionWasmUrl = process.env.NEXT_PUBLIC_SESSION_WASM_URL,
): Pick<PostextSandboxProps, "engine" | "sessionWasmUrl"> {
  return sessionWasmUrl && new URLSearchParams(search).get("engine") === "native" ? { engine: "native", sessionWasmUrl } : {};
}
