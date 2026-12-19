// Runs the reference web client's actual crypto against a disposable local server.
const input = JSON.parse(await new Response(Deno.stdin.readable).text());
const source = Deno.readTextFileSync(Deno.args[0]);
const pins = new Map();
const web = new Function("localStorage", "document", `${source}\nreturn BelkaCrypto;`)(
    { getItem: key => pins.get(key) ?? null, setItem: (key, value) => pins.set(key, value) },
    { documentElement: { dataset: { messageLimit: 5000 } } },
);
const target = new URL(input.origin);
if (target.hostname !== "127.0.0.1" || target.protocol !== "http:") {
    throw new Error("The integration test requires a loopback server");
}
async function request(path, body, session) {
    const headers = {};
    if (session) headers.Authorization = `Bearer ${session.token}`;
    if (body) headers["Content-Type"] = "application/json";
    const response = await fetch(new URL(path, target), {
        method: body ? "POST" : "GET",
        headers,
        body: body ? JSON.stringify(body) : undefined,
    });
    if (!response.ok) throw new Error(`${path}: HTTP ${response.status}`);
    return response.json();
}
const account = await request("/login", await web.credentials("bob", input.password, false));
const bob = await web.unlock(account, input.password);
const route = `/conversations/${input.room}`;
const [messages, keys] = await Promise.all([request(`${route}/messages`, null, account), request(`${route}/keys`, null, account)]);
const message = messages.find(message => message.id === input.messageId);
if (!message || await web.decrypt(bob, message) !== input.text) {
    throw new Error("Reference web crypto did not decrypt the Rust message");
}
const reply = JSON.stringify({ belka_reply_v1: { id: message.id, author: "alice", text: input.text }, text: "Web Crypto reply" });
await request(`${route}/messages`, { payload: await web.encrypt(bob, input.room, reply, keys) }, account);
