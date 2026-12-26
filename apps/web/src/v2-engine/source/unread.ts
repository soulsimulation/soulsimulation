/** An answer the page has no use for, a file that is not there yet or a refusal, is read to its end and dropped. Left
 *  alone it holds its request open until the read's own limit gives it up seconds later, and the browser lists it as
 *  failed. Read, not cancelled: on HTTP/1.1 cancelling an answer still on its way ends the connection with it. */
export function drop(res: Response): void {
  if (!res.bodyUsed) void res.arrayBuffer().catch(() => {});
}
