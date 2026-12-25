# Who may edit every world of the site

An operator of the site can edit each of its worlds beside the world's creator: send edits, undo them, and upload and
list the world's files. What it can do and read is in [God Mode](../../../docs/architecture/godmode.md#operators-of-the-site).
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
is touched. The person can ask for a token of any world of the site from then on.

## Take it away

```
directoryd site-operator take <account id> --by "<who says so>" --env-file <the unit's settings>
```

The operator's next edit is refused in every world, and what is signed in ends within about 15 seconds. What was edited stays, as
the operator's, and can be undone by each world's creator. Given again it is another role: a computer that was
connected as an operator before has to be approved again.

## Look

```
directoryd site-operator list --env-file <the unit's settings>
```

It prints who has the role, since when and by whose word, and every giving and taking there was.

## If something is wrong

| It says | What to do |
|---|---|
| `account.unknown` | Nobody signed in on this site with that account yet, or the id is misspelt |
| `directory-unreachable` | The directory isn't running, or listens elsewhere: `--directory` |
| `not-an-operator` for an account that `list` shows | The running directory has no worlds of its own (`DIRECTORYD_TEMPLATES` isn't set), or the command wrote to another store: give it the unit's own `--env-file` |
| `store-unreachable` | The store can't be reached: nothing was changed. While that lasts operators are refused, and creators as well |
| `operators-unreadable` | The object isn't what this version writes. Nothing was changed; nobody is an operator until it reads again |
