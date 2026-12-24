/** Lets the user choose a file. Nothing comes back when they think better of it. A phone opens its camera for `camera`. */
export function pickFile(accept: string, camera = false): Promise<File | undefined> {
  const input = Object.assign(document.createElement("input"), { type: "file", accept, ...(camera && { capture: "environment" }) });
  return new Promise((done) => {
    input.onchange = () => done(input.files?.[0]);
    input.oncancel = () => done(undefined);
    input.click();
  });
}
