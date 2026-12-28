# Who may edit every world of the site

An operator of the site can edit each of its worlds beside the world's creator: send edits, undo them, and upload,
list and remove the world's files. A file that only the world's recorded past needs can be removed too, when the request
says so: a replay is then drawn without it. What an operator can do and read is in
[God Mode](../../../docs/architecture/godmode.md#operators-of-the-site).
The role belongs to an account. Only the command below gives it or takes it away, on the machine that runs the
directory, with the settings of the directory's own unit.

## Give it

1. The person signs in on the site once, so that the account is there. Its id starts with `acct_`.
2. On the directory's machine, as the user that runs the directory:

   ```
   directoryd site-operator give <account id> --by "<who says so>" --directory <the directory's own address:port> --env-file <the unit's settings>
   ```

   `--directory` is the loopback address the directory listens on: it alone reads the accounts, and names the
   principal of that one. `--env-file` is the file the unit reads its store from (`DIRECTORYD_WORLD_STORE` and the
   store's keys); give it again for a second file.

It answers `<account id> is an operator now (role <n>)`. What changes is one object in the directory's store,
`site-operators`: the account in its list and a line in its log. Nothing is restarted, and no world, creator or sign-in
is touched. The person can connect a computer as an operator from then on (`login <world url> --operator` in the client,
approved once: on the site while signed in, or [by an administrator](#approve-a-computer-by-hand) on the directory's
machine). That connection ends after 30 days; `--again` and one more approval make the next. Nothing else asks for an operator's token: a web sign-in does not, whoever has it.

## Approve a computer by hand

For an account that has the role already, an administrator can approve a computer's `login --operator` on the
directory's machine instead of the person doing it on the site. As the user that runs the directory:

```
directoryd site-operator approve <request id> --account <account id> --computer "<its name>" --by "<who says so>" --pairing <the directory's pairing store> --env-file <the unit's settings>
```

The request id is the `aq_...` at the end of the link that `login <world url> --operator` prints. **Take it only from a
login you have just started yourself, on a computer you know, never from a message, an issue or a page:** whoever started
it can edit every world of the site afterwards. `--computer` is the name that computer goes by: give it one of its own
with `--device "<name>"` at its first `login`, else it is called `this computer`, as most are. If the request comes from
another one, nothing is approved, and the refusal says which computer and agent it is from, its code and its age.
`--pairing` is the file the directory's own `--pairing` names; the directory goes on running.

It approves that one request, if it was made within the last hour and still waits, and gives nobody the role. The
connection is the one the site would have made: for 30 days, only while that giving of the role stands, its token
handed to that computer alone. It shows under "Connected agents" in the account menu of the site, where Disconnect ends
it. An administrator ends it, or refuses a request that still waits, with:

```
directoryd site-operator end <request id> --by "<who says so>" --pairing <the directory's pairing store> --env-file <the unit's settings>
```

Without a request id, take the role (below): none of the account's operator connections is good after that. What a
connection already has in hand goes on for up to 15 minutes after its end, as below; `take` is the command that stops
somebody at once. Each approval and each end by hand leaves a line that `list` prints. No request over the network does
either.

## Take it away

```
directoryd site-operator take <account id> --by "<who says so>" --env-file <the unit's settings>
```

The operator's next edit is refused in every world, and what is signed in ends within about 15 seconds. To end
somebody's right at once, this is the command: a connection that ends (Disconnect, `logout`, its 30 days) gets no new
token, but one it already has goes on until that token ends, up to 15 minutes. What was edited stays, as
the operator's. Each world's creator can undo it until that world restarts, as with edits of its own; after that the
world's log still says whose each edit was. Given again it is another role: a computer that was connected as an operator
before has to be approved again.

## Look

```
directoryd site-operator list --env-file <the unit's settings>
```

It prints who has the role, since when and by whose word, and every giving, taking, approval and end by this command
there was. An approval on the site leaves no line here.

A file of a world that somebody removed is in that world's gateway log: `upload <hash> (<state>) removed by an operator
of the site`, with the operator's id.

## Before going back to an older directory

A directory from before operators knows only ordinary connections. It finds none by an operator's token, but it lists
an operator's connection among the account's own and takes one that still waits for its Approve as an ordinary one. So before the switch:

1. Each operator logs its computers out: `logout --as <the connection's name>` on the computer, or Disconnect under
   "Connected agents" in the account menu of the site.
2. `directoryd site-operator list` and then `take` for each account. An older directory has no such command; the list
   stays as it is in the store.

After the switch nobody is an operator there. Back on a directory that knows them, `give` and connect again.

## If something is wrong

| It says | What to do |
|---|---|
| `account.unknown` | Nobody signed in on this site with that account yet, or the id is misspelt |
| `directory-unreachable` | The directory isn't running, or listens elsewhere: `--directory` |
| `not-an-operator` for an account that `list` shows | The running directory has no worlds of its own (`DIRECTORYD_TEMPLATES` isn't set), or the command wrote to another store: give it the unit's own `--env-file` |
| `request-unknown`, `request-answered`, `request-old` | The request isn't there, is used up, refused or replaced by a newer one, or was made more than an hour ago: `login --operator --again` makes a new one |
| `request-not-operators` | It asks for an ordinary connection: only the account's owner approves that, on the site |
| `another-computer` | The request is from another computer than you named. If you don't know it, `end` it |
| `connection-over` | It had ended already. Nothing was changed |
| `pairing-store` | `--pairing` names no file, or one this user may not write. Nothing was made or changed |
| `recorded-not-approved` | The line was written, the connection was not made. The same command may be run again; it leaves a second line |
| `ended-not-recorded` | It has ended; only its line is missing |
| `store-unreachable` | The store can't be reached: nothing was changed. While that lasts operators are refused, and creators as well |
| `operators-unreadable` | The object isn't what this version writes. Nothing was changed; nobody is an operator until it reads again |
