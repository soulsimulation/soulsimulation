import {useSyncExternalStore} from 'react';
import {CHOICE_WORDS,chooseConversation,CONVERSATION_CHOICES,conversationChoice,onConversationChoice,type ConversationChoice as Choice} from './conversation-look.ts';
import './ConversationChoice.css';

/** The Camera menu's choice: how conversation is shown (#10938). */
export function ConversationChoice(){
 const choice=useSyncExternalStore(onConversationChoice,conversationChoice,()=>'automatic' as const);
 return <label className="conversation-choice">Conversation<select value={choice} onChange={e=>chooseConversation(e.target.value as Choice)}>{CONVERSATION_CHOICES.map(c=><option key={c} value={c}>{CHOICE_WORDS[c]}</option>)}</select></label>;
}
