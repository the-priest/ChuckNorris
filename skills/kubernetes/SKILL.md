---
name: kubernetes
description: Write manifests and Helm charts that hold, and find out why a pod doesn't start or can't be reached. Use for k8s, k3s, kubectl, Helm, pods, ingress and rollouts.
license: MIT
metadata:
  title: Kubernetes
  group: code
  credit: Chuck
  files: chart.yaml, kustomization.yaml, k8s/*, helm/*
  errors: crashloopbackoff, imagepullbackoff
  when: kubernetes/k8s/k3s/kubectl/helm/helm chart/pod/pods/crashloopbackoff/imagepullbackoff/ingress/minikube/argocd, deployment yaml/helm/helm chart/kubectl/pod/pods/ingress/k8s/k3s/minikube/crashloopbackoff
---

# Kubernetes

**Which cluster?** `kubectl config current-context` before every change, and say it to the user. Production gets nothing without a yes. Look with `kubectl diff -f`, try with `--dry-run=server`.

Is Kubernetes needed at all? One server, a handful of services: compose does it with a tenth of the trouble. Say it once.

## A pod doesn't run

```bash
kubectl get pods -o wide; kubectl describe pod X | tail -30; kubectl logs X --previous --tail=60; kubectl get events --sort-by=.lastTimestamp | tail -20
```

| State | Cause |
|---|---|
| `Pending` | no room (requests too big), a volume that isn't bound, taints: the events say which |
| `ImagePullBackOff` | name or tag wrong, private registry without `imagePullSecrets`, wrong architecture |
| `CrashLoopBackOff` | it starts and dies: `logs --previous`; missing config, a probe that kills it too early |
| `OOMKilled` (137) | limit too low or a leak: `kubectl top pod` |
| `CreateContainerConfigError` | a ConfigMap or Secret (or a key in it) isn't there |
| `Running`, `0/1` | the readiness probe fails: ask its URL from inside |
| Stuck in `Terminating` | a finalizer, or the node is gone |

Inside without a shell: `kubectl debug -it X --image=busybox --target=<container>`.

## It runs, but nobody gets there

From the inside out: `kubectl port-forward pod/X 8080:8080` works? › `kubectl get endpointslices -l kubernetes.io/service-name=S` has addresses? (empty: the **selector** doesn't match the labels, or it isn't ready) › `targetPort` is the port of the container? › Ingress: class, host, path, certificate; the controller's own log › NetworkPolicy › DNS (`nslookup S.namespace`).

## What belongs into every Deployment

- An image with a fixed version, never `latest`.
- `resources.requests` measured, a **memory** limit; a CPU limit often only makes it slow.
- `readinessProbe` (may it get traffic?) and, more careful, `livenessProbe` (must it be shot?). Never the database in the liveness probe: one hiccup and everything restarts. Slow start: `startupProbe`.
- Two or more copies, `maxUnavailable: 0`, a `PodDisruptionBudget`, spread over nodes. It must end cleanly on SIGTERM.
- `runAsNonRoot`, `readOnlyRootFilesystem`, `allowPrivilegeEscalation: false`, no service account token if it isn't needed.
- Secrets come from outside (External Secrets, SOPS, Sealed Secrets). Base64 isn't encryption.

## Helm

`helm create` as a start, then throw away what isn't used. Few values with good names. `helm lint`, `helm template . | kubectl apply --dry-run=server -f -`, `helm diff upgrade`. Upgrade with `--atomic`. A checksum of the ConfigMap as annotation, so that pods restart when it changes.

## Back

`kubectl rollout status deploy/X --timeout=3m`; not good: `kubectl rollout undo deploy/X`. What was changed by hand is undone by GitOps minutes later: change it in the repository.

Done when the rollout is through, the address answers **from outside**, and one pod can be deleted without anybody noticing.
