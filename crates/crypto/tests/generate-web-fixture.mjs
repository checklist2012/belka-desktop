// deno run --allow-read generate-web-fixture.mjs /path/to/static/crypto.js > web-v2.56.json
const source = Deno.readTextFileSync(Deno.args[0]);
const pins = new Map();
const crypto = new Function("localStorage", "document", `${source}\nreturn BelkaCrypto;`)(
    { getItem: key => pins.get(key) ?? null, setItem: (key, value) => pins.set(key, value) },
    { documentElement: { dataset: { messageLimit: 5000 } } },
);
const make = async (id, name, password) => {
    const account = { id, ...await crypto.credentials(name, password, true) };
    const session = await crypto.unlock(account, password);
    const peer = { user_id: id, username: name, crypto_public_key: account.crypto_public_key };
    return { account, session, peer, password };
};
const alice = await make(2, "alice", "fixture-only-alice");
const bob = await make(11, "белка", "fixture-only-🐿️");
const text = "Здравствуй / 你好 / नमस्ते 🐿";
const message = {
    id: 1,
    conversation_id: 73,
    ...alice.peer,
    display_name: "Alice",
    avatar_emoji: "🐿",
    created_at: 1700000000,
    payload: await crypto.encrypt(alice.session, 73, text, [alice.peer, bob.peer]),
};
if (await crypto.decrypt(bob.session, message) !== text) throw new Error("Web fixture failed");
const key = await crypto.pairKey(alice.session, bob.peer);
const mediaText = "relay frame";
const {iv, ciphertext} = await crypto.sealMedia(key, 73, 2, 11, 3, new TextEncoder().encode(mediaText));
const media = new Uint8Array(21 + ciphertext.byteLength);
new DataView(media.buffer).setBigInt64(0, 2n);
media[8] = 3;
media.set(iv, 9);
media.set(new Uint8Array(ciphertext), 21);
console.log(JSON.stringify({ alice: alice.account, bob: bob.account, password: bob.password,
    message, text, media: [...media], mediaText,
    fingerprint: await crypto.fingerprint(alice.peer.crypto_public_key) }, null, 2));
