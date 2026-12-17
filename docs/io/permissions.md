# Permissions

<!-- audited: 2026-12-15 -->

Set a path's permission bits, owner and times, ask whether this process may use a path, and choose the bits a new entry takes.

[Files](files.md) lists every call that touches the disk, and says how each
one runs. Every call here needs the `:fs` and the `:io` capability. A failure
signals `:io-error`, and its `:path` names the path.

## Permission bits

`(file/chmod path mode)` sets the permission bits of what `path` names, and
answers true. `mode` is an integer from 0 to `0o7777`. The low nine bits grant
read, write and execute to the owner, the group and others, and the three above
them are setuid, setgid and sticky. A mode outside that range signals
`:argument-error`. `file/chmod` follows a symlink, as `chmod(2)` does.

`(get (file/stat path) :permissions)` reads the bits back, with the file type
bits above them, so mask the answer with `0o7777`.

```lisp
(with-temp-dir dir
  (let [p (path/join dir "secret")]
    (file/write p "x")
    (assert (= (file/chmod p 0o600) true))
    (assert (= (bit/and (get (file/stat p) :permissions) 0o7777) 0o600))
    (let [[ok? err] (protect (file/chmod p 0o10000))]
      (assert (not ok?))
      (assert (= (get err :error) :argument-error) "a mode past 0o7777"))))
```

## Owner and group

`(file/chown path uid gid)` sets the owner and the group of what `path` names,
and answers true. Each ID is an integer from 0 to 4294967294, or nil to leave
it as it is. The kernel reads 4294967295 as "leave it", which nil spells, so
that ID signals `:argument-error`, as one out of range does.
`file/chown` follows a symlink, and `file/lchown` changes the link itself.
Only a privileged process may give a file to another user. The owner of a file
may set its group to any group the process belongs to.

`(sys/uid)`, `(sys/gid)` and `(sys/euid)` answer the process's real user ID,
its real group ID and its effective user ID. A file the process makes belongs
to its effective user ID.

```lisp
(with-temp-dir dir
  (let [p (path/join dir "mine")
        link (path/join dir "link")]
    (file/write p "x")
    (assert (= (get (file/stat p) :uid) (sys/euid)))
    (assert (= (file/chown p (sys/euid) nil) true) "a file may stay its owner's")
    (file/symlink p link)
    (let [gid (get (file/lstat link) :gid)]
      (assert (= (file/lchown link nil gid) true)))
    (assert (integer? (sys/uid)))
    (assert (integer? (sys/gid)))))
```

## Times

`(file/set-times path :accessed t :modified t)` sets the access time and the
modification time of what `path` names, and answers true. Each time is seconds
since the epoch, an integer or a float, as `file/stat` reports `:accessed` and
`:modified`. A key left out leaves that time as it is. `file/set-times` follows
a symlink. A time that is not a finite number signals `:argument-error`, and
any other key signals `:value-error`, as an unknown keyword does for every
call. No call sets the creation time, which the filesystem keeps for itself.

```lisp
(with-temp-dir dir
  (let [p (path/join dir "dated")]
    (file/write p "x")
    (assert (= (file/set-times p :accessed 1000000000 :modified 1500000000.5)
               true))
    (assert (= (get (file/stat p) :accessed) 1000000000.0))
    (assert (= (get (file/stat p) :modified) 1500000000.5))
    (file/set-times p :modified 1600000000)
    (assert (= (get (file/stat p) :accessed) 1000000000.0) "a key left out stays")
    (assert (= (get (file/stat p) :modified) 1600000000.0))))
```

## Whether this process may use a path

`(path/readable? path)`, `(path/writable? path)` and `(path/executable? path)`
ask the kernel whether this process may read, write or execute what `path`
names. Each asks `faccessat(2)` with `AT_EACCESS`, so the answer is for the
effective user and group IDs, the IDs an open checks. Each answers false for a
path it cannot reach, and never fails. A privileged process may read and write
anything, and may execute a file that grants any execute bit.

The answer can change before the next call acts on it. So a program that must
not fail opens the path and handles the error.

```lisp
(with-temp-dir dir
  (let [p (path/join dir "script")]
    (file/write p "x")
    (file/chmod p 0o644)
    (assert (path/readable? p))
    (assert (not (path/executable? p)))
    (file/chmod p 0o755)
    (assert (path/executable? p))
    (assert (not (path/readable? (path/join dir "missing"))))))
```

## The bits a new entry takes

`file/mkdir`, `file/mkdir-all`, `file/create-new` and `file/mkfifo` take
`:mode`, an integer from 0 to `0o7777`. The kernel clears from it each bit the
process's umask holds, so the new entry takes `mode` less the umask's bits.
Use `file/chmod` to set bits that the umask must not change. `file/mkdir-all`
gives the mode to every directory it makes, and leaves alone each one already
there. A mode that is not an integer signals `:type-error`, one out of range
signals `:argument-error`, and any other key signals `:value-error`.

| Call | Its mode when no `:mode` is given |
|------|-----------------------------------|
| `file/mkdir`, `file/mkdir-all` | `0o777` |
| `file/create-new`, `file/mkfifo` | `0o666` |
| `file/mktempdir` | `0o700`, and it takes no `:mode` |
| `file/mktemp` | `0o600`, and it takes no `:mode` |

```lisp
(with-temp-dir dir
  (let [d (path/join dir "private")
        f (path/join dir "lock")]
    (assert (= (file/mkdir d :mode 0o700) true))
    (assert (= (bit/and (get (file/stat d) :permissions) 0o777) 0o700))
    (file/mkdir-all (path/join dir "a" "b") :mode 0o700)
    (assert (= (bit/and (get (file/stat (path/join dir "a")) :permissions) 0o777)
               0o700)
            "every directory it makes")
    (file/create-new f :mode 0o600)
    (assert (= (bit/and (get (file/stat f) :permissions) 0o777) 0o600))
    (let [[ok? err] (protect (file/mkdir (path/join dir "c") :mode "rwx"))]
      (assert (= (get err :error) :type-error)))))
```
