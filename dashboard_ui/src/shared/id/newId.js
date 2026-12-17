// Random identities for draft records (folder restoreId, folder-trash entries).
// Kept out of domain/ so that pure code receives the generator instead of reaching for crypto.
export const newId = () => crypto.getRandomValues(new Uint32Array(4)).join("-");
