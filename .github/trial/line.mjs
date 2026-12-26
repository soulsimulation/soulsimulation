// one browser at a time: here every scene has a machine of its own
export async function take() { return { card: 0, release() {} }; }
