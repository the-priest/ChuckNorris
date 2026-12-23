---
name: virtual-machines
description: Set up and repair virtual machines with virt-manager, GNOME Boxes or VirtualBox, for Windows, tests or old software. Use for VMs, "Windows inside Linux" or trying out a system.
license: MIT
metadata:
  title: A computer in the computer
  group: computer
  credit: Chuck
  hint: VMs, Windows inside Linux
  when: virtual machine/virtual machines/virtualbox/vmware/qemu/kvm/virt-manager/gnome boxes/hyper-v, vm/vms + @broken/set up/network/slow/windows/@make/install/shared/clipboard, windows + inside linux/in a window/in linux/within linux, try other distros/try out other distros/try another distro, vm has no network, vm has no internet, in the vm + @broken, without touching/without changing/without risking/without installing + my system/my computer/my laptop/my pc/my setup/it, try/test + arch/another linux/a distro/windows/software/linux + safely/without/sandbox/throwaway
---

# Virtual machines

## Which one

- **Windows or a Linux for every day**: KVM with **virt-manager**; GNOME Boxes when it should be simple. Fast, and in every distribution.
- **VirtualBox**: when a ready image (`.ova`) or a course asks for it. Its kernel modules break with new kernels: `dkms`, `linux-headers`, and Secure Boot signing.
- Only one Windows program? Wine or Bottles first (```skill gaming```): lighter by gigabytes.
- Only another Linux in the terminal? A container (`distrobox create -i fedora`), in seconds.

```pc
lscpu | grep -i virtualization; ls -l /dev/kvm; free -h; df -h ~; id -nG; systemctl is-active libvirtd virtqemud 2>/dev/null
```

No `/dev/kvm`: "VT-x"/"SVM" is off in the BIOS. Install `virt-manager qemu-full` (Arch), `virt-manager qemu-system-x86 ovmf swtpm-tools` (Debian, Ubuntu), `@virtualization` (Fedora). The user into the group `libvirt`, then log in again.

## Windows

1. The ISO from Microsoft's own page. It runs without a key, with a watermark; a licence is theirs to have.
2. In virt-manager before the installation, "customise": firmware **UEFI with Secure Boot**, add a **TPM 2.0** (emulated), 4 cores, 8 GB, 64 GB disk or more, disk and network on **virtio**.
3. Second CD drive with `virtio-win.iso` (from Fedora's page): in the installer "load driver" › `viostor`, or it sees no disk. After it, run `virtio-win-guest-tools.exe`: network, screen size, clipboard.
4. For 3D and games a VM isn't it, unless a second graphics card is passed through: that's a weekend.

## It has no network

- libvirt: `virsh net-list --all`, `virsh net-start default && virsh net-autostart default`. Docker and firewalld get in its way: is `virbr0` there, does the firewall forward?
- VirtualBox: NAT for "just internet", bridged when others should reach it (often not over Wi-Fi).
- Windows without virtio drivers sees no card: pick `e1000e` for now.

## Slow

Type of processor `host-passthrough`, virtio instead of IDE/SATA, disk image on an SSD, not more cores than half of what is there, "Hyper-V enlightenments" for Windows. If `/dev/kvm` isn't used, everything is emulated and crawls.

## Good habits

- **A snapshot before each experiment**, and take it back afterwards. It is no backup; the image itself has to be copied while the machine is off.
- Shared folder: `virtiofs`, or simply SMB or LocalSend. What's shared is also what a virus inside can reach. For suspicious files: no sharing, no network, throw the snapshot away.
- Disks: `qcow2` grows by itself, and shrinks only by `virt-sparsify`.

Done when it starts, has network and a proper screen size, and they know how to start it and how to shut it down (inside, not by pulling the plug).
