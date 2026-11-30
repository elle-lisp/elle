(elle/epoch 20)
# audited: 2026-11-30
# Bytes image/encode writes in one process decode in another, across boot modes, and a decode leaves no file in TMPDIR.
# tests/cli/overview.md
# docs/impl/send/bytes.md
# docs/impl/send/plan.md

(include-file "../runner/lib/harness.lisp")

(defn encoder [path]
  "A program that writes the image of one value of every admitted row to
   PATH."
  (string "(def v (letrec [even (fn [n] (if (= n 0) true (odd (- n 1))))\n"
          "                odd (fn [n] (if (= n 0) false (even (- n 1))))]\n"
          "  {:list (list 1 \"two\" :three) :string \"s\" :bytes (bytes 1 2 255)\n"
          "   :array [1 [2 3]] :set |1 2 \"three\"| :struct {:a 1 \"b\" [2]}\n"
          "   :float 1.5 :symbol 'sym :keyword :kw\n"
          "   :syntax (syntax/<-datum nil '(a (b c)))\n"
          "   :param *stdout* :even even :say (fn [] (println \"decoded\"))}))\n"
          "(let [p (port/open-bytes \"" path "\" :write)]\n"
          "  (port/write p (image/encode v))\n" "  (port/close p))\n"))

(defn decoder [path]
  "A program that decodes the image at PATH and asserts every row."
  (string "(def v (image/decode (let [p (port/open-bytes \"" path "\" :read)]\n"
          "                         (port/read-all p))))\n"
          "(assert (= v:list (list 1 \"two\" :three)) \"list\")\n"
          "(assert (= v:string \"s\") \"string\")\n"
          "(assert (= v:bytes (bytes 1 2 255)) \"bytes\")\n"
          "(assert (= v:array [1 [2 3]]) \"array\")\n"
          "(assert (= v:set |1 2 \"three\"|) \"set\")\n"
          "(assert (= v:struct {:a 1 \"b\" [2]}) \"struct\")\n"
          "(assert (= v:float 1.5) \"float\")\n"
          "(assert (= v:symbol 'sym) \"symbol\")\n"
          "(assert (= v:keyword :kw) \"keyword\")\n"
          "(assert (= (syntax/->datum v:syntax) '(a (b c))) \"syntax\")\n"
          "(assert (= (parameterize ((v:param :rebound)) (*stdout*)) :rebound)\n"
          "        \"the decoded *stdout* is another parameter here\")\n"
          "(assert (= (v:even 10) true) \"a letrec closure\")\n" "(v:say)\n"))

(defn hydrated? [r]
  "Whether the start R left says its boot hydrated an image."
  (any? (fn [l]
          (and (string/starts-with? l "[trace:boot]")
               (string/contains? l "image-hydrate"))) (lines r:err)))

(with-temp-dir dir
  (let [image (string "--boot-image=" (path/join dir "boot"))
        stored (elle-run ["--cache=" image "-e" "(+ 1 2)"])]
    (assert (= stored:exit 0) (string "the storing start failed: " stored:err))

    # The encoding process boots from the image and the decoding one from
    # source. A parameter crosses as its id, so the counter-factual is a
    # source boot whose *stdout* has another id than the image's: the decoded
    # parameter then rebinds some other parameter, or none.
    (eprintln "scenario: bytes an image boot encoded decode after a source boot")
    (let [bin (path/join dir "value.image")
          enc (elle-run ["--cache=" image "--trace=boot"
                         (write-fixture dir "enc.lisp" (encoder bin))])
          dec (elle-run ["--cache=" "--boot-image=off"
                         (write-fixture dir "dec.lisp" (decoder bin))])]
      (assert (= enc:exit 0) (string "the encoding start failed: " enc:err))
      (assert (hydrated? enc)
              (string "the encoding start booted from source, so both boots "
                      "are source boots: " enc:err))
      (assert (= dec:exit 0) (string "the decoding start failed: " dec:err))
      (assert (string/contains? dec:out "decoded")
              (string "the decoded closure printed nothing: " dec:out)))

    # The bytes column refuses a parameter past the mark the first boot left,
    # so both boots must leave it in one place. The counter-factual is a
    # source boot that mints a parameter the image does not carry: a
    # parameter one process makes after its boot is then a boot parameter to
    # the other.
    (eprintln "scenario: a source boot and an image boot leave one mark")
    (let [probe "(println (make-parameter 0))"
          src (elle-run ["--cache=" "--boot-image=off" "-e" probe])
          img (elle-run ["--cache=" image "--trace=boot" "-e" probe])]
      (assert (and (= src:exit 0) (= img:exit 0))
              (string "a probe start failed: " src:err img:err))
      (assert (hydrated? img)
              (string "the image probe booted from source: " img:err))
      (assert (= src:out img:out)
              (string "the first parameter after a source boot is " src:out
                      " and after an image boot " img:out)))

    # Where the kernel mints a memfd, a decode names no file at all.
    # Elsewhere it unlinks its file before it writes a byte. The
    # counter-factual is a decode that leaves a named file behind.
    (eprintln "scenario: a decode leaves no file in TMPDIR")
    (let [tmp (path/join dir "tmp")
          bin (path/join dir "residue.image")]
      (file/mkdir tmp)
      (let [enc (elle-run ["--cache=" image
                           (write-fixture dir "enc2.lisp" (encoder bin))])
            dec (elle-run ["--cache=" image
                           (write-fixture dir "dec2.lisp" (decoder bin))]
                          :env (put (sys/env) "TMPDIR" tmp))]
        (assert (= enc:exit 0) (string "the encoding start failed: " enc:err))
        (assert (= dec:exit 0) (string "the decoding start failed: " dec:err))
        (assert (empty? (file/ls tmp))
                (string "the decode left files in TMPDIR: " (file/ls tmp)))))))

(eprintln "all image-bytes scenarios passed")
