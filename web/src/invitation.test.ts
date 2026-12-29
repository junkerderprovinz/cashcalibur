import { expect, test } from "vitest";
import { canShare, invitationFor, linkOf, mailTo } from "./invitation.ts";

const LINK = "https://coin.example/#/einladung/a1b2";

test("the link leads to where the app is open", () => {
  expect(linkOf("a1b2", { origin: "https://coin.example", pathname: "/" } as Location)).toBe(LINK);
});
test("the message greets by name and carries the link on its own", () => {
  const { title, text, url } = invitationFor("Mara", LINK);
  expect(title).toBe("Einladung zu CashCalibur");
  expect(text).toMatch(/^Hallo Mara, /);
  expect(text).not.toContain(LINK);
  expect(url).toBe(LINK);
});
test("a mail has no receiver yet and keeps text and link whole", () => {
  const mail = new URL(mailTo(invitationFor("Jörg & Mara", LINK)));
  expect(mail.protocol + mail.pathname).toBe("mailto:");
  expect(mail.searchParams.get("subject")).toBe("Einladung zu CashCalibur");
  expect(mail.searchParams.get("body")).toMatch(/^Hallo Jörg & Mara, [^]+\r\n\r\nhttps:\/\/coin\.example\/#\/einladung\/a1b2$/);
  expect(mail.href).not.toContain("+");
});
test("only a browser that can share this is asked to", () => {
  const message = invitationFor("Mara", LINK);
  const share = async () => undefined;
  expect(canShare({} as Navigator, message)).toBe(false);
  expect(canShare({ share } as unknown as Navigator, message)).toBe(true);
  expect(canShare({ share, canShare: () => false } as unknown as Navigator, message)).toBe(false);
  expect(canShare({ share, canShare: (m: unknown) => m === message } as unknown as Navigator, message)).toBe(true);
});
