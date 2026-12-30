This is egui-wgpu 0.31.1, vendored under its upstream MIT/Apache licenses.
Berry adds an opt-in backdrop hook to native color-only, single-sample painting.
It reuses the screenshot color attachment for compositing, splits the ordered
draw list only when a lens needs preceding pixels, and copies just the requested
region. Applications without backdrop callbacks keep the original render path.
