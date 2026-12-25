import { expect, test } from "vitest";
import { goesTo } from "./at-home.ts";

test("a server in the own network keeps the bookings at home", () => {
  for (const address of ["http://192.168.1.5:11434", "http://ki-server:11434", "ki-server:11434", "localhost:1234", "http://127.0.0.1", "10.1.2.3", "http://172.20.0.2:8000", "http://100.64.0.7", "http://[::1]:8080", "http://[fd00::1]", "http://[fe80::1]:80", "https://ki.local", "ki.lan:80", "https://ki.home.arpa/v1", "ki.fritz.box"])
    expect(goesTo(address), address).toBeNull();
});
test("any other address is named", () => {
  expect(goesTo("https://api.example.com/v1")).toBe("api.example.com");
  expect(goesTo(" api.example.com:443 ")).toBe("api.example.com");
  expect(goesTo("http://8.8.8.8:80")).toBe("8.8.8.8");
  expect(goesTo("https://localhost@ki.example")).toBe("ki.example");
  expect(goesTo("https://10.example.com")).toBe("10.example.com");
  expect(goesTo("https://192.168.1.5.example.com")).toBe("192.168.1.5.example.com");
  expect(goesTo("http://172.32.0.1")).toBe("172.32.0.1");
  expect(goesTo("http://[2606:4700::1111]")).toBe("[2606:4700::1111]");
});
test("nothing typed yet leads nowhere", () => {
  expect(goesTo("")).toBeNull();
  expect(goesTo("http://")).toBeNull();
});
