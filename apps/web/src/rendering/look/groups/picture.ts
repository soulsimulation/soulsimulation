// #10507: how finely the picture itself is drawn.
export const picture = {
  /** Samples a pixel gets where an edge crosses it: 4 or 2, and never more than the page takes. They are most of what the
   *  picture's buffers weigh, and what a card with slow memory feels first. */
  edges: 4,
};
