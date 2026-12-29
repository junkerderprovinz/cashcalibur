// A device keeps look and lock under the app's former name until its first start under the new one.
for (const old of Object.keys(localStorage).filter((key) => key.startsWith("coinrealm-"))) {
  const key = old.replace("coinrealm", "cashcalibur");
  if (localStorage.getItem(key) === null) localStorage.setItem(key, localStorage.getItem(old)!);
  localStorage.removeItem(old);
}
export {};
