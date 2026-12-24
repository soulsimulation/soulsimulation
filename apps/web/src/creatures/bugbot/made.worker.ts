import { make, type Ask } from './made.ts';

const port = self as unknown as { onmessage: (e: MessageEvent<{ id: number; ask: Ask }>) => void; postMessage(m: unknown, move: ArrayBuffer[]): void };
port.onmessage = ({ data: { id, ask } }) => {
  const made = make(ask);
  port.postMessage({ id, made }, Object.values(made).flatMap((v) => (ArrayBuffer.isView(v) ? [v.buffer as ArrayBuffer] : [])));
};
