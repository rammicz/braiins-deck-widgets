# Agent instructions

## Always deploy widget changes to the Braiins Deck

After any change to a widget (or to a shared crate it uses), build it and upload it to the owner's Deck. A change is not finished until the upload succeeds.

```bash
python .scripts/build_all.py --widget <widget-name> --upload http://192.168.0.9
```

- Run the widget's tests first: `cargo test -p <widget-name>`.
- For a shared crate change, upload every widget that depends on it.
- A successful upload returns `HTTP 200` with `"outcome"` in the response. Re-uploading the same version works (`reinstalled`), so no version bump is needed just to deploy.
- If the address does not answer, find the device on the local network (its web page title is `Braiins DECK`) and update the address here.
