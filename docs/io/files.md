# Files

<!-- audited: 2026-12-29 -->

The `file/` functions move contents through ports; the metadata calls and `path/` probes run off the scheduler thread.

[I/O](../io.md) holds ports and the scheduler that runs every call here.
`(doc name)` gives each function's arguments and answer.

## Contents move through ports

The calls in this table are standard library functions. Each opens a port on
its file, moves the contents with the port calls, and closes the port whether
it succeeds or fails:

| Call | Port calls | Answers |
|------|------------|---------|
| `file/read` | `port/open :read`, `port/read-all` | the text |
| `file/read-bytes` | `port/open-bytes :read`, `port/read-all` | the contents, as [bytes](../bytes.md) |
| `file/lines` | `port/open :read`, `port/read-line` to the end | a list of the lines, without their newlines |
| `file/write` | `port/open :write`, `port/write` | `true` |
| `file/write-bytes` | `port/open-bytes :write`, `port/write` | `true` |
| `file/append` | `port/open :append`, `port/write` | `true` |
| `file/append-bytes` | `port/open-bytes :append`, `port/write` | `true` |
| `file/copy` | `port/open-bytes` on each file, `port/read` and `port/write` in chunks | `true` |

So each takes what a port takes. Other fibers run while it waits, and a cancel
stops it as it stops a port read or write. On a fifo, a read waits for a
writer and a write waits for a reader, and `ev/timeout` ends either wait. A
copy reads its source as a stream, so the source may be a fifo too. Once the
contents are in, the copy takes the source's read, write and execute bits,
`mode & 0o777`, through `file/chmod`, so the umask does not change them. The
setuid, setgid and sticky bits stay behind, as `cp` without `-p` leaves them.

The errors are the port calls' own. An open that fails raises `:io-error`, and
its `:path` names the file the open failed on. `file/read` and `file/lines`
raise `:encoding-error` for text that is not UTF-8, and no other call decodes.
A denied capability stops the call at its open, so the denial names the open in
the table.

`file/write` and `file/append` take a string, and `file/write-bytes` and
`file/append-bytes` take bytes. Content of any other type raises `:type-error`
before the open, so the file stays as it was.

```lisp
(with-temp-dir dir
  (let [log (path/join dir "log")]
    (assert (= (file/write log "one\n") true))
    (file/append log "two\n")
    (file/chmod log 0o640)
    (file/copy log (path/join dir "copy"))
    (assert (= (file/read (path/join dir "copy")) "one\ntwo\n"))
    (assert (= (bit/and (get (file/stat (path/join dir "copy")) :permissions)
                        0o777)
               0o640)
            "the copy takes the source's permission bits")
    (assert (= (file/lines log) (list "one" "two")))
    (assert (= (file/read-bytes log) (bytes "one\ntwo\n")))
    (let [raw (path/join dir "raw")]
      (file/write-bytes raw (bytes 255 0))
      (file/append-bytes raw (bytes 1))
      (assert (= (file/read-bytes raw) (bytes 255 0 1))))
    (let [[ok? err] (protect (file/read (path/join dir "missing")))]
      (assert (= (get err :error) :io-error))
      (assert (= (get err :path) (path/join dir "missing"))))
    (let [f (fiber/new (fn [] (file/read log)) |:io :error| :deny |:io|)]
      (fiber/resume f)
      (assert (= (get (fiber/value f) :primitive) "port/open")
              "a fiber denied :io stops at the open"))
    (let [f (fiber/new (fn [] (file/copy log (path/join dir "again")))
                       |:io :error| :deny |:io|)]
      (fiber/resume f)
      (assert (= (get (fiber/value f) :primitive) "port/open-bytes")
              "a copy stops at its binary open"))))
```

## Metadata off the scheduler thread

The calls that read or change metadata, and the `path/` probes that touch the
disk, run off the scheduler thread. On Linux most go to io_uring, and the rest
run on the I/O thread pool, as everything does on other platforms
([the two platforms](../impl/io/platforms.md)). Other fibers run while one
waits for the disk.

| Calls | Do |
|-------|----|
| `file/stat`, `file/lstat`, `file/size`, `file/ls`, `file/readlink`, `file/statvfs` | read metadata |
| `file/mkdir`, `file/mkdir-all`, `file/create-new`, `file/mkfifo`, `file/symlink`, `file/link` | make an entry |
| `file/delete`, `file/delete-dir`, `file/delete-dir-all`, `file/rename`, `file/truncate` | remove, move or cut short |
| `file/mktempdir`, `file/mktemp` | make an entry with a name nothing holds |
| `file/chmod`, `file/chown`, `file/lchown`, `file/set-times` | change permissions, owner and times ([permissions](permissions.md)) |
| `file/sync` | flush a file to storage |
| `path/exists?`, `path/file?`, `path/dir?`, `path/canonicalize` | probe a path |
| `path/readable?`, `path/writable?`, `path/executable?` | ask whether this process may use a path ([permissions](permissions.md)) |

Each needs both the `:fs` and the `:io` capability, as `port/open` does
([bits](../signals/bits.md)). A failure signals `:io-error`, and its `:path`
names the path the call acts on. That is the old path for a rename or a link,
and the link itself for a symlink. The `?` probes answer false for a path they
cannot reach, and never fail; `path/canonicalize` fails. `path/cwd` and
`path/absolute` read only the process's working directory, and return at once.

```lisp
(with-temp-dir dir
  (file/write (path/join dir "log") "one\ntwo\n")
  (assert (= (file/size (path/join dir "log")) 8))
  (assert (= (get (file/stat dir) :file-type) "dir"))
  (assert (= (file/ls dir) (list "log")))
  (let [[ok? err] (protect (file/stat (path/join dir "missing")))]
    (assert (= (get err :path) (path/join dir "missing"))))
  (assert (not (path/exists? (path/join dir "missing"))))
  (let [[ok? err] (protect (path/canonicalize (path/join dir "missing")))]
    (assert (= (get err :error) :io-error))))
```

A metadata call reaches the scheduler as a read does. A fiber whose mask names
`:io` catches its request, and `:deny |:io|` stops it:

```lisp
(with-temp-dir dir
  (let [f (fiber/new (fn [] (file/stat dir)) |:io|)]
    (assert (io-request? (fiber/resume f)) "the stat waits on the scheduler"))
  (let [f (fiber/new (fn [] (path/exists? dir)) |:io :error| :deny |:io|)]
    (fiber/resume f)
    (assert (= (get (fiber/value f) :primitive) "path/exists?")
            "a fiber denied :io cannot probe the disk")))
```

`file/ls`, `file/mkdir-all`, `file/delete-dir-all` and `path/canonicalize`
take one step per entry, or per component of the path. `ev/timeout` and a
cancel stop them between two steps. A stopped delete leaves the entries it has
not reached, and a stopped `file/mkdir-all` keeps the directories it made.

Every other call here but `file/sync` is one blocking step that nothing
interrupts.
`ev/timeout` and a cancel discard the answer, and a call already under way runs
on to its end. So does a step already inside its call, such as a step on a
mount that has stopped answering. A stat or a probe of a
fifo opens nothing and answers at once, and so does a list of a directory that
holds one.

## Links

`(file/symlink target link)` makes `link` a symbolic link that holds `target`,
as `ln -s target link` does. The target is text, and need not exist.
`(file/readlink link)` answers that text, and fails on a path that is not a
symlink. `(file/link old new)` makes `new` a second name for the file `old`
names, as `ln old new` does. Each fails when its new name exists already.

```lisp
(with-temp-dir dir
  (let [target (path/join dir "target")
        soft (path/join dir "soft")
        hard (path/join dir "hard")]
    (file/write target "hello")
    (assert (= (file/symlink target soft) true))
    (assert (= (file/readlink soft) target))
    (assert (get (file/lstat soft) :is-symlink))
    (assert (= (file/link target hard) true))
    (assert (= (get (file/stat target) :nlinks) 2) "two names, one file")
    (assert (= (file/read hard) "hello"))
    (let [[ok? err] (protect (file/readlink target))]
      (assert (not ok?) "a regular file holds no target")
      (assert (= (get err :path) target)))
    (let [[ok? err] (protect (file/symlink target soft))]
      (assert (not ok?))
      (assert (= (get err :path) soft) "the error names the link"))))
```

## Making a file

`(file/create-new path)` makes an empty file at `path`, and fails with
`:io-error` when anything is there already, a dangling symlink included. The
check and the create are one step, `O_CREAT | O_EXCL`, so of two processes
that race for one path exactly one wins. A lock file can rest on that.
`(file/mkfifo path)` makes a fifo. Both take `:mode`, as `file/mkdir` and
`file/mkdir-all` do, and [permissions](permissions.md) says what the bits mean.

`(file/truncate path len)` sets the file's length to `len` bytes. It discards
what lies past `len`, and an extension reads as zero bytes. A negative `len`
signals `:argument-error`.

```lisp
(with-temp-dir dir
  (let [lock (path/join dir "lock")]
    (assert (= (file/create-new lock) true))
    (assert (= (file/size lock) 0))
    (let [[ok? err] (protect (file/create-new lock))]
      (assert (not ok?) "the second create finds the first")
      (assert (= (get err :error) :io-error)))
    (file/write lock "0123456789")
    (assert (= (file/truncate lock 4) true))
    (assert (= (file/read lock) "0123"))
    (file/truncate lock 6)
    (assert (= (file/size lock) 6) "an extension reads as zeros"))
  (let [fifo (path/join dir "fifo")]
    (assert (= (file/mkfifo fifo) true))
    (assert (= (get (file/stat fifo) :file-type) "other"))))
```

## Filesystem space

`(file/statvfs path)` answers the size and use of the filesystem that holds
`path`, as `statvfs(3)` reports them:

| Key | Holds |
|-----|-------|
| `:block-size` | the unit of the block counts, in bytes |
| `:blocks` | the blocks the filesystem holds |
| `:blocks-free` | the blocks no file holds |
| `:blocks-available` | the free blocks a process without privilege may take |
| `:files` | the inodes the filesystem holds |
| `:files-free` | the inodes no file holds |
| `:files-available` | the free inodes a process without privilege may take |
| `:name-max` | the longest name a directory entry may hold, in bytes |
| `:readonly` | true when the filesystem is mounted read-only |

```lisp
(with-temp-dir dir
  (let [fs (file/statvfs dir)]
    (assert (> (get fs :block-size) 0))
    (assert (<= (get fs :blocks-available) (get fs :blocks-free) (get fs :blocks)))
    (assert (= (get fs :readonly) false) "a temp root takes writes")))
```

## Syncing to storage

`(file/sync path)` flushes the file or directory at `path` to stable storage,
as `fsync(2)` does, and answers nil. It opens `path` for reading, so a path
that does not exist, or that the process cannot read, raises `:io-error`. A
path that names neither a file nor a directory, such as a fifo, raises
`:io-error` at once.

A rename is durable only after its directory is synced too:

```lisp
(with-temp-dir dir
  (let [tmp (path/join dir "state.tmp")
        final (path/join dir "state")]
    (file/write tmp "v2")
    (assert (nil? (file/sync tmp)) "sync the new contents first")
    (file/rename tmp final)
    (assert (nil? (file/sync dir)) "then the directory that holds the rename")
    (assert (= (file/read final) "v2"))
    (let [[ok? err] (protect (file/sync (path/join dir "missing")))]
      (assert (not ok?))
      (assert (= (get err :error) :io-error)))))
```

## Temporary files

`file/mktempdir` creates a directory with a unique name under the platform
temp root, and returns its path. The root is `TMPDIR` on Unix, the per-user
folder on macOS, and `%TEMP%` on Windows, so a script never hardcodes `/tmp`.
Point `TMPDIR` at a tmpfs such as `/dev/shm` to keep scratch I/O in RAM. The
runtime makes each name from the process id and a counter, and retries on a
collision, so two processes cannot race to one name as fixed scratch
filenames do. The directory's mode is `0o700`, as `mkdtemp(3)` makes one, so
no other user can list it under a shared root.

`file/mktemp` makes an empty file the same way, with mode `0o600`, and returns
its path. Delete it when you are done. A cancelled `file/mktemp` or
`file/mktempdir` removes what it made, because nobody else learns the name.

```lisp
(let [tmp (file/mktemp)]
  (assert (= (file/size tmp) 0))
  (assert (= (bit/and (get (file/stat tmp) :permissions) 0o777) 0o600))
  (file/delete tmp))
(let [dir (file/mktempdir)]
  (assert (= (bit/and (get (file/stat dir) :permissions) 0o777) 0o700))
  (file/delete-dir dir))
```

`with-temp-dir` scopes one to a body and deletes it on the way out —
recursively, error or not. `file/delete-dir-all` is the underlying recursive
delete (`file/delete-dir` only removes empty directories).

```lisp
(with-temp-dir dir
  (file/write (path/join dir "scratch.txt") "data")
  (assert (= (file/read (path/join dir "scratch.txt")) "data")))
```

The delete runs when `ev/abort`, `ev/timeout` or `ev/race` ends the body too.
It starts once the body's own operation has ended, so it never meets a write
still landing in the directory. It finishes after the abort returns, so join
the fiber to wait for it:

```lisp
(let [cell @[nil]
      body (ev/spawn (fn [] (with-temp-dir dir (put cell 0 dir) (ev/sleep 10))))]
  (while (nil? (get cell 0)) (ev/sleep 0.001))
  (ev/abort body)
  (ev/join-protected body)
  (assert (not (path/exists? (get cell 0))) "the aborted body's directory is gone"))
```
