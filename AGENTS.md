# Simple Tomography Simulator
A very simple synth image tomography simulator

* Rust code compiled to desktop and web (WASM)
* using egui
* based on LabVIEW Example

360 degrees acquisition around simple phantom with three round objects.
Visualization of then beam and sum showing CT image formation "in progress"

GUI Animation:

![](assets/tomo_simu.gif)

## LabVIEW Code

This solution based on LabVIEW tomography example.

Block Diagram:

![image-20261115015547067](assets/image-20261115015547067.png)

Draw circle:

![image-20261115015639604](assets/image-20261115015639604.png)

Draw Filled :

![image-20261115015735189](assets/image-20261115015735189.png)

Calc tomography:

![image-20261115015841820](assets/image-20261115015841820.png)