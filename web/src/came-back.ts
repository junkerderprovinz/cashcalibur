const query = new URLSearchParams(location.search);
/** What a bank has sent the browser back with. It is read once, since the address would keep it. */
export const cameBack = { bank: query.get("bank"), trouble: query.get("trouble") };
if (cameBack.bank || cameBack.trouble) history.replaceState(null, "", location.pathname + location.hash);
