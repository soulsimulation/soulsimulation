/** A page that goes out as a live stream: the stream tool (tools/film/stream) opens it with `?onair=1`. It draws the world as any visitor's page does;
 *  only the lines that ask a visitor to press, open or reload something stay away, since whoever watches a stream can do none of it. */
export const onAir = (search: string): boolean => new URLSearchParams(search).has('onair');
