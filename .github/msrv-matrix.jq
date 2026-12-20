.packages
| map(select(
    .rust_version == null
    and any(.targets[].kind[]; . != "bench" and . != "custom-build")
  ) | .name) as $missing
| if $missing == [] then .
  else error("missing package.rust-version: " + ($missing | join(", ")))
  end
| [
  .[]
  | select(.rust_version != null)
  | {package: .name, toolchain: (
      .rust_version
      | if test("^[0-9]+\\.[0-9]+$") then . + ".0" else . end
    )}
]
| group_by(.toolchain)
| map({toolchain: .[0].toolchain, packages: map(.package)})
