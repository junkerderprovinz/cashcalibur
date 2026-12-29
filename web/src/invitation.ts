/** What goes out with an invitation, in the form the browser shares it. */
export interface Message { title: string; text: string; url: string }

export const linkOf = (code: string, at: Pick<Location, "origin" | "pathname"> = location) => `${at.origin}${at.pathname}#/einladung/${code}`;
export const invitationFor = (name: string, url: string): Message => ({
  title: "Einladung zu CashCalibur",
  text: `Hallo ${name}, hier ist dein persönlicher Link zu CashCalibur. Öffne ihn und such dir ein Passwort aus, dann bist du dabei. Er gilt sieben Tage und nur ein einziges Mal.`,
  url,
});
/** Most computers cannot share, and no browser does without https. */
export const canShare = (browser: Navigator, message: Message) => !!browser.share && (browser.canShare?.(message) ?? true);
export const mailTo = (m: Message) => `mailto:?subject=${encodeURIComponent(m.title)}&body=${encodeURIComponent(`${m.text}\r\n\r\n${m.url}`)}`;
