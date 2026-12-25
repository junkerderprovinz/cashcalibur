const query = new URLSearchParams(location.search);
/** What a bank has sent the browser back with. It is read once, since the address would keep it. `known` is the number of the newest account from before, where the bank brings one that is new. */
export const cameBack = { bank: query.get("bank"), trouble: query.get("trouble"), known: query.get("known") };
if (cameBack.bank || cameBack.trouble) history.replaceState(null, "", location.pathname + location.hash);
