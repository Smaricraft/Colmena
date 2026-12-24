# Preview mode (temporary)

This folder holds the read-only preview that wires `@colmena/office` and `@colmena/world` with sample data. It does not call the core or import `@colmena/contracts`.

When live wiring is merged (features 009 T5, 012 T5, and related tasks), remove the preview by deleting this folder and the preview switch plus home button in `src/App.tsx`.