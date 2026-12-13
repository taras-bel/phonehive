# PhoneHive

VoIP corporate-directory enumerator for Cisco CallManager (CUCM), written in
Rust. It mimics a Cisco IP phone: it fetches the phone's SEP configuration,
reads the directory/auth URLs and posts directory searches to
`xmldirectory*.jsp`, harvesting name/extension pairs.

> **Authorized testing only.** Only query systems you own or have written
> permission to test.

## Features

- **Phone config acquisition**:
  - `--tftp <server> --mac <MAC>` downloads `SEP<MAC>.cnf.xml` over TFTP
    (RFC 1350, no privileges needed) and can save it (`--save-cnf`).
  - `--cnf <file>` reads a local SEP XML.
  - `directoryURL`, `authenticationURL`, `informationURL`, `servicesURL` and
    `processNodeName` are parsed, and the target host/port/path are derived
    from `directoryURL` when `-h` is not given.
- **Directory enumeration**: default seeds `a-z0-9`, custom seeds (`-s`),
  single query for everything the server returns (`--list-all`).
- **Pagination**: when a response fills `--page-size`, the filter is deepened
  breadth-first by one character (bounded by `--max-depth`) to bypass CUCM
  result caps.
- **Auth**: HTTP basic auth with `--user`/`--pass` (many CUCM directory
  services protect the search endpoint).
- **Output**: table, CSV (`-o`), JSON (`-j`); verbose per-seed logging.

## Usage

```
phonehive (-h <host> | --cnf <file> | --tftp <server> --mac <mac>) [options]

  -h, --host <host>        CallManager host (or derived from the config)
      --cnf <file>         local SEP<MAC>.cnf.xml
      --tftp <server>      TFTP server for the phone config
      --tftp-port <port>   TFTP port (69)
      --mac <MAC>          phone MAC (required with --tftp)
      --save-cnf <file>    save the fetched config
  -p, --port <port>        HTTP port (80)
  -u, --path <path>        directory service path (/ccmcip/xmldirectoryinput.jsp)
      --https              use HTTPS
      --insecure           accept invalid TLS certificates
  -s, --seeds <list>       comma-separated seed prefixes (default a-z0-9)
      --list-all           one empty-filter query
      --paginate           deepen filters on full pages
      --page-size <n>      page size that signals truncation (100)
      --max-depth <n>      maximum filter depth (6)
      --user/--pass        HTTP basic auth
  -o, --output <csv>       CSV output
  -j, --json <file>        JSON output
  -t, --timeout <sec>      request/TFTP timeout (10)
  -v, --verbose            per-seed logging
```

Examples:

```powershell
# Fetch the phone config over TFTP and enumerate with pagination
.\phonehive.exe --tftp 10.0.0.10 --mac 00:1e:f7:28:9c:8e --list-all --paginate --json out.json

# Use a saved config
.\phonehive.exe --cnf SEP001EF7289C8E.cnf.xml --list-all

# Direct target with basic auth
.\phonehive.exe -h cucm.example -p 8080 --user diruser --pass secret -s Jo,Al
```

## Build

Windows:

```powershell
.\build.ps1
```

Linux / macOS:

```bash
cargo build --release
```

## Tests

```powershell
.\verify.ps1
```

Starts a mock CUCM (with page-cap mode and a 60-entry dataset) and a mock TFTP
server, then checks list-all, seeds, CSV/JSON, pagination, error handling and
the TFTP -> config -> directory flow. Unit tests cover directory XML, TFTP
packet layout and SEP config parsing.

## Limitations

- DHCP Option 150 discovery and CDP/VLAN sniffing from the original tool are
  not implemented: they need raw sockets and elevated privileges.
- AVM/AVM2-style phone services beyond the directory are not queried.
- HTTP basic auth only; no NTLM/Kerberos for the directory endpoint.

## License

GPL-3.0-or-later.
