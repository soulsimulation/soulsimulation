// one browser on this runner: nobody to wait for
export const take = async () => ({ card: 'hosted', since: Date.now(), limitS: 9999, release() {} });
