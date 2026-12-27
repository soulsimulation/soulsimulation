# Retire a list of one account's Souls

For an owner who asks for their own Souls to be retired and does not do it from their Souls page. Use it only on the directory machine, with the directory's direct HTTP loopback origin (`<origin>` below), and only for Souls whose owner has said yes to each by name. **Retiring is for good:** no command brings a Soul back.

1. Take a fresh copy of the directory's pairing store, and check that it opens. Write the account's id, alone, into a file (`<file>`) that only you can read (`chmod 600`); the command refuses one that others can read. It is not on the command line, where other users of the machine could see it.
2. Show the list. This changes nothing:

   ```
   node v2/tools/ops/retire-souls.mjs --account <file> <soul> [<soul> ...] --directory <origin>
   ```

   Each line has the Soul's name, its world, when an agent was last paired with it, whether one is connected now, and how many approved pairings it has whose key nobody has collected yet. A Soul's id here (`<soul>`) is `soul-<32 hex>-<number>`; the client shows the same Soul as `s_<32 hex>-<number>`. One list is of one account and at most 50 Souls; a longer one is refused `list-size`: make two.
3. Compare the names with what the owner said yes to.
4. Retire them: the same command with `--yes --record <new file>`. The file must not exist yet and must be outside this repository. The list is shown to the directory once more and written to the file before anything is retired, and the outcome after it.
5. If a line says `PENDING`, that world has not taken it yet (below). Ask again until none does; the command's exit status is 1 until then:

   ```
   node v2/tools/ops/retire-souls.mjs --account <file> <soul> [<soul> ...] --directory <origin> --check
   ```
6. In each world, check that the bodies are gone, that what they held lies where they stood, and that the other Souls are there.

**All or none.** The whole list is refused, and nothing is changed, if one Soul in it:

| Reason | Meaning |
|---|---|
| `not-yours` | belongs to another account |
| `unknown-soul` | is not known here, or was never paired, so nobody can say whose it is |
| `soul-retired` | is retired already |
| `creator` | has the id a person makes worlds with: an account's, a paired creator's, or the creator's of a placed world whom no account holds |
| `not-a-soul`, `named-twice` | is no Soul's id, or is in the list twice |
| `world-unknown`, `world-unplaced` | has no world noted, or one that is not placed here, so nobody would take its body out; a directory with no map of its worlds refuses every Soul so |
| `world-unclear` | has a key for another world than the one noted; also when its world was renamed since it was paired |

For `world-unclear` there are two ways on: leave that Soul out, with the owner's yes to the shorter list, or have its agent pair again and show the list again. Never edit the directory's store by hand.

Running the same list a second time is therefore refused `soul-retired` and changes nothing.

**What happens.** It is the retirement the owner's own page does. The directory has the Soul retired at once. Its world's files are then written on that world's machine: from there on its keys are refused, and the running world takes its body out and puts down what it held. The world is not restarted. A retired Soul is refused `soul-retired`; its open pairings end with it. What the Soul made stays. The past still shows it.

**`PENDING: retired in the directory, not yet taken by world <name>`.** The Souls are retired and will not come back, but that world's files are not known to be written: its bodies may still stand and its keys may still open. The directory tries again by itself while the world is placed here. `--check` tries again now and says which worlds are left. If one stays, look at that machine's disk, its host agent and the directory's log.

**If it breaks off,** it is not known whether the Souls are retired. Show the list again without `--yes`: Souls that are refused `soul-retired` are retired, so ask with `--check`. A directory that cannot read its accounts or its Souls refuses the list `store`, and one that cannot read its map of worlds or who a placed world's creator is, `store-error` or `world-authority-...`; neither changes anything. Its log names the world when that world's record could not be read. If the log says nothing, compare the world's record with the map; a world no longer placed stays `PENDING`.

Neither the output nor the record has the account's id. The directory's log has a short hash of it, as its other lines do. Keep the record private all the same: it has names. Delete the account's file when you are done. The directory refuses the command `operator.direct-only` from anywhere but its own machine; do not change a proxy to get around that.
