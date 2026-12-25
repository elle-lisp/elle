(elle/epoch 22)
; audited: 2026-12-24
;; A URL parser for a client of any scheme, and the target a request line names.
;; docs/stdlib/url.md
;;
;; Loaded via:
;;   (def url ((import "std/url")))
;;
;; Exports: {:parse :target}

(fn []

  (defn cut [s delimiter]
    "Split s at its first delimiter into [before after]. With no delimiter in
     s, before is s and after is nil. string/split cuts at bytes, so a mark
     beside the delimiter stays with its part."
    (let [[before & after] (string/split s delimiter)]
      [before
       (unless (empty? after)
         (string/fuse ...(interpose delimiter after)))]))

  (defn parse [url schemes kind]
    "Parse url into {:scheme :host :port :path :query}. schemes is a struct
     from each scheme the caller speaks to its default port. The path is '/'
     when url has none, the query is nil when url has none, and a '#fragment'
     is dropped. A URL it refuses signals kind, with the :url and a :reason of
     :unsupported-scheme, :empty-host or :bad-port."
    (defn refuse [reason message]
      (error {:error kind :reason reason :url url :message message}))
    (let* [[scheme tail] (cut url "://")
           default-port (get schemes scheme)]
      (when (or (nil? tail) (nil? default-port))
        (refuse :unsupported-scheme (string "URL must start with "
                                      (string/join
                                        (map (fn [s] (string s "://"))
                                          (keys schemes)) " or "))))
      ; Cut in this order: the text of a fragment may hold ? and /, and the
      ; text of a query may hold / and : (RFC 3986).
      (let* [[before-fragment _] (cut tail "#")
             [before-query query] (cut before-fragment "?")
             [authority after-slash] (cut before-query "/")
             [host port-text] (cut authority ":")
             port (if (nil? port-text) default-port (parse-int port-text))]
        (when (empty? host) (refuse :empty-host "empty host"))
        (unless (<= 0 port 65535) (refuse :bad-port "port is not in 0 to 65535"))
        {:scheme scheme
         :host host
         :port port
         :path (string/fuse "/" (or after-slash ""))
         :query query})))

  (defn target [path query]
    "The target a request line names: path, then '?' and query unless query is
     nil."
    (if (nil? query) path (string/fuse path "?" query)))

  {:parse parse :target target})
