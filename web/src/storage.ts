/** Partidas y estados, guardados en este navegador (IndexedDB). */
const STORE = "saves";

export type Kind = "battery" | "state";

let database: Promise<IDBDatabase> | undefined;

function result<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function open(): Promise<IDBDatabase> {
  if (!database) {
    const request = indexedDB.open("dotmatrix", 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE);
    database = result(request);
    // Si falla, la próxima vez se vuelve a intentar.
    database.catch(() => (database = undefined));
  }
  return database;
}

export async function load(game: string, kind: Kind): Promise<Uint8Array | undefined> {
  const store = (await open()).transaction(STORE).objectStore(STORE);
  return result(store.get(`${game}:${kind}`));
}

export async function save(game: string, kind: Kind, bytes: Uint8Array): Promise<void> {
  const transaction = (await open()).transaction(STORE, "readwrite");
  transaction.objectStore(STORE).put(bytes, `${game}:${kind}`);
  // No está guardado hasta que termina la transacción entera.
  await new Promise<void>((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = transaction.onabort = () => reject(transaction.error);
  });
}
