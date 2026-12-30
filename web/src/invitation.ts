import { t } from "./i18n.ts";

/** What goes out with an invitation, in the form the browser shares it. */
export interface Message { title: string; text: string; url: string }

export const linkOf = (code: string, at: Pick<Location, "origin" | "pathname"> = location) => `${at.origin}${at.pathname}#/einladung/${code}`;
export const invitationFor = (name: string, url: string): Message => ({
  title: t("Invitation to CashCalibur"),
  text: t("Hello {name}, here's your personal link to CashCalibur. Open it and choose a password, and you're in. It's valid for seven days and works only once.", { name }),
  url,
});
/** Most computers cannot share, and no browser does without https. */
export const canShare = (browser: Navigator, message: Message) => !!browser.share && (browser.canShare?.(message) ?? true);
export const mailTo = (m: Message) => `mailto:?subject=${encodeURIComponent(m.title)}&body=${encodeURIComponent(`${m.text}\r\n\r\n${m.url}`)}`;
