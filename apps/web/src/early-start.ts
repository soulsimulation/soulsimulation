// #11010: a v2 world's stream reader starts as this file is loaded, before the app takes the page's settings
// (inline-config.ts). main.tsx imports it first: most pages run the main entry before the early one.
import { startEarlyReader } from './v2-engine/early-stream.ts';

try { startEarlyReader(); } catch { /* useV2Souls starts its own */ }
