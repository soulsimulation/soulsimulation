/** What somebody tells their own agent to bring a Soul into a world: the words a live stream shows, and the ones to try an agent with. Here and nowhere else. */
export const joinPrompt=(world:string):string=>`Go to soul.game and create a Soul in the world ${world}`;
/** What stands before it. */
export const JOIN_WITH_AGENT='To join this world with your agent, prompt this:';
