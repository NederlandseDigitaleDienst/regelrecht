package main

import (
	"context"
	"fmt"
	"time"

	batchv1 "k8s.io/api/batch/v1"
	corev1 "k8s.io/api/core/v1"
	apierrors "k8s.io/apimachinery/pkg/api/errors"
	apimeta "k8s.io/apimachinery/pkg/api/meta"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime"
	"k8s.io/apimachinery/pkg/runtime/schema"
	ctrl "sigs.k8s.io/controller-runtime"
	"sigs.k8s.io/controller-runtime/pkg/builder"
	"sigs.k8s.io/controller-runtime/pkg/client"
	"sigs.k8s.io/controller-runtime/pkg/handler"
	"sigs.k8s.io/controller-runtime/pkg/log"
	"sigs.k8s.io/controller-runtime/pkg/predicate"
	"sigs.k8s.io/controller-runtime/pkg/reconcile"

	"code.digitaledienst.overheid.nl/regelrecht/fieldlab-2026/packages/fundament-plugin/api/v1alpha1"
)

// retryRequeue is how soon a RegelHet refused for a hostname another one
// holds is looked at again: that one may be deleted without an event here.
const retryRequeue = 5 * time.Minute

// Reasons in the conditions.
const (
	reasonInvalidSpec    = "InvalidSpec"
	reasonHostnameInUse  = "HostnameInUse"
	reasonReleaseReady   = "ReleaseReady"
	reasonReleasePending = "ReleasePending"
	reasonReleaseStalled = "ReleaseStalled"
	// reasonChartNotInCommit: the commit in spec.version has no chart, for
	// instance one from before charts/regelhet existed.
	reasonChartNotInCommit = "ChartNotInCommit"
	// reasonStableNeedsProductionCerts: stable mode on an installation with
	// ACME staging, whose certificates the server does not trust.
	reasonStableNeedsProductionCerts = "StableNeedsProductionCerts"
	// reasonStableLoginStep: stable mode on a case with a simulated login
	// step (inloggen.inlogstap).
	reasonStableLoginStep = "StableLoginStep"
	// reasonNotStarting: a container of the release keeps failing; the
	// message says which and why.
	reasonNotStarting = "NotStarting"
)

// RegelHetReconciler makes, for each RegelHet, the Flux objects that run
// it, in the namespace of the object and owned by it. Deleting a RegelHet
// therefore deletes its HelmRelease, and helm-controller uninstalls the
// release with everything in it, the database and its volume included. It
// writes what it finds back into the status.
type RegelHetReconciler struct {
	// Client reads the RegelHet objects and the Flux objects from the
	// manager's cache.
	Client client.Client
	// Uncached reads past the cache: one Secret by name, so the plugin needs
	// get on Secrets and no informer over every Secret of the cluster, and
	// the ConfigMaps of a snapshot by label, so it needs no watch on those.
	Uncached client.Reader
	// Logs reads the log of the snapshot Job, where it writes the copy of
	// the case (snapshot.go).
	Logs logReader
	// Namespaces reads one Namespace past the cache, for its project label,
	// when a RegelHet names an Organisatie in another namespace.
	Namespaces client.Reader
	Scheme     *runtime.Scheme
	Config     pluginConfig
	// Parties asks a running release which parties its policy asks
	// something of; the Service inside the cluster when nil.
	Parties PartiesReader
	// Now is the clock of the start-up grace of a pod; time.Now when nil.
	Now func() time.Time
}

func (r *RegelHetReconciler) now() time.Time {
	if r.Now != nil {
		return r.Now()
	}
	return time.Now()
}

// SetupWithManager registers the reconciler: it runs for every change of a
// RegelHet and of a GitRepository, HelmRelease or snapshot Job it owns.
func (r *RegelHetReconciler) SetupWithManager(mgr ctrl.Manager) error {
	owned := func(gvk schema.GroupVersionKind) *unstructured.Unstructured {
		obj := &unstructured.Unstructured{}
		obj.SetGroupVersionKind(gvk)
		return obj
	}
	err := ctrl.NewControllerManagedBy(mgr).
		Named("regelhet").
		For(&v1alpha1.RegelHet{}).
		Owns(owned(gitRepositoryGVK)).
		Owns(owned(helmReleaseGVK)).
		Owns(&batchv1.Job{}).
		// The pods of the release are Helm's, not the plugin's, so they are
		// watched by their labels rather than owned.
		Watches(&corev1.Pod{}, podToRegelHet()).
		// A RegelHet that names an organisatie joins it once it appears,
		// and runs on its own again once it goes.
		// Only on a change of its spec: its status changes with every phase
		// of every member, and resolveOrganisatie reads the spec alone.
		Watches(&v1alpha1.Organisatie{}, handler.EnqueueRequestsFromMapFunc(r.namingRegelHets),
			builder.WithPredicates(predicate.GenerationChangedPredicate{})).
		// A party and its executor look at each other: the executor links
		// the RegelHet instances that name it, and a party links once its
		// executor named the parties of its case (parties.go).
		Watches(&v1alpha1.RegelHet{}, handler.EnqueueRequestsFromMapFunc(r.linkedRegelHets)).
		Complete(r)
	if err != nil {
		return fmt.Errorf("register the RegelHet controller: %w", err)
	}
	return nil
}

// namingRegelHets are the RegelHet instances that name the Organisatie obj.
func (r *RegelHetReconciler) namingRegelHets(ctx context.Context, obj client.Object) []reconcile.Request {
	var all v1alpha1.RegelHetList
	if err := r.Client.List(ctx, &all); err != nil {
		log.FromContext(ctx).Error(err, "list the regelhets that name an organisatie", "organisatie", client.ObjectKeyFromObject(obj))
		return nil
	}
	var out []reconcile.Request
	for i := range all.Items {
		w := &all.Items[i]
		if w.Spec.Organisatie != nil && organisatieKey(w) == client.ObjectKeyFromObject(obj) {
			out = append(out, reconcile.Request{NamespacedName: client.ObjectKeyFromObject(w)})
		}
	}
	return out
}

// Reconcile brings one RegelHet to its spec.
func (r *RegelHetReconciler) Reconcile(ctx context.Context, req ctrl.Request) (ctrl.Result, error) {
	var w v1alpha1.RegelHet
	if err := r.Client.Get(ctx, req.NamespacedName, &w); err != nil {
		if !apierrors.IsNotFound(err) {
			return ctrl.Result{}, err
		}
		// Gone: the garbage collector removes what it owned. The Keycloak
		// Secret stays, like the databases the chart keeps: a new RegelHet
		// of this name takes up the Keycloak database, whose realm holds
		// the client secrets and the admin password of that Secret.
		return ctrl.Result{}, nil
	}
	if !w.DeletionTimestamp.IsZero() {
		return ctrl.Result{}, nil
	}
	before := w.DeepCopy()
	result, err := r.reconcile(ctx, &w)
	w.Status.ObservedGeneration = w.Generation
	if patchErr := r.Client.Status().Patch(ctx, &w, client.MergeFrom(before)); patchErr != nil && !apierrors.IsNotFound(patchErr) {
		return ctrl.Result{}, fmt.Errorf("write the status of %s: %w", req.NamespacedName, patchErr)
	}
	return result, err
}

func (r *RegelHetReconciler) reconcile(ctx context.Context, w *v1alpha1.RegelHet) (ctrl.Result, error) {
	h := setAddresses(w, r.Config.Domain)
	reason, message, err := regelhetRefusal(ctx, r.Client, r.Config, w)
	if err != nil {
		return ctrl.Result{}, err
	}
	if reason != "" {
		// A refused RegelHet is on no organisatie's list either.
		apimeta.RemoveStatusCondition(&w.Status.Conditions, v1alpha1.ConditionOrganisatieFound)
		refuse(w, reason, message)
		if reason == reasonHostnameInUse || reason == reasonNameInUse {
			// The other one may be deleted without an event here.
			return ctrl.Result{RequeueAfter: retryRequeue}, nil
		}
		return ctrl.Result{}, nil
	}
	// Only for a spec the plugin accepts: a refused one serves no discovery.
	if w.Spec.Fsc4b.Enabled {
		w.Status.Fsc4bDiscoveryURL = "https://" + h.burger + fsc4bDiscoveryPath
	}

	organisatie, stop, err := r.organisatieOf(ctx, w)
	if stop != nil || err != nil {
		return orZero(stop), err
	}
	executor, stop, err := r.executorOf(ctx, w)
	if stop != nil || err != nil {
		return orZero(stop), err
	}
	token, err := r.tokenState(ctx, w)
	if err != nil {
		return ctrl.Result{}, err
	}
	w.Status.Token = token
	snap, err := r.reconcileSnapshot(ctx, w)
	if err != nil {
		return ctrl.Result{}, err
	}
	apimeta.SetStatusCondition(&w.Status.Conditions, snap.condition)
	running, stop, err := r.runningOrPending(ctx, w, snap)
	if stop != nil || err != nil {
		return orZero(stop), err
	}
	w.Status.Snapshot = &v1alpha1.SnapshotStatus{Commit: running.commit, ConfigMaps: running.configMaps}
	if reason, message := loginStepRefusal(w, running); reason != "" {
		refuse(w, reason, message)
		return ctrl.Result{}, nil
	}

	// The values follow the status too (the peers of the parties), so the
	// release is built again after the parties changed them.
	release := func() *unstructured.Unstructured {
		values := chartValues(w, r.Config, running)
		if organisatie != nil {
			values["organisatie"] = organisatieValues(organisatie, r.Config)
		}
		if executor != nil {
			values = partyValues(values, w, executor, r.Config)
		}
		return newHelmRelease(w, values)
	}

	objects := []*unstructured.Unstructured{newGitRepository(w, w.Spec.Version, r.Config), release()}
	// The executor's server names the parties its case asks something of,
	// and the RegelHet instances that run as one of them are linked. When
	// that changes them, the executor's release is applied again with its
	// new peers. Only a server that did not name its parties yet is asked
	// again soon.
	parties := func(released metav1.Condition) (time.Duration, error) {
		peersChanged, requeue, err := r.reconcileParties(ctx, w, released.Status == metav1.ConditionTrue)
		if err != nil {
			return 0, err
		}
		if peersChanged {
			if err := r.apply(ctx, w, release()); err != nil {
				return 0, err
			}
		}
		// The old snapshot goes once the release of w runs the new one.
		if snap.current != nil && r.releaseRuns(ctx, w.Namespace, w.Name, snap.current) {
			if err := r.deleteOldSnapshots(ctx, w, snap.current); err != nil {
				return 0, err
			}
		}
		return minRequeue(requeue, snap.requeue), nil
	}
	result, err := runRelease(ctx, releaseDeps{Client: r.Client, Scheme: r.Scheme, Now: r.now()}, w, w.Spec.Version, objects, regelhetStatus(w), parties)
	if err == nil && snap.condition.Status != metav1.ConditionTrue && snap.condition.Reason != reasonSnapshotPending {
		// A new snapshot failed; the release goes on with the old one.
		refuse(w, snap.condition.Reason, fmt.Sprintf("%s; the regelhet still runs the copy of commit %s", snap.condition.Message, running.commit))
	}
	return result, err
}

// runningOrPending is the snapshot the release runs: the one of the spec as
// it is now, or, while a new one is taken or fails, the one it ran before.
// Without either there is nothing to install yet; w is then marked pending
// or failed after its snapshot condition, and the non-nil result says when
// to look again.
func (r *RegelHetReconciler) runningOrPending(ctx context.Context, w *v1alpha1.RegelHet, snap snapshotState) (*snapshot, *ctrl.Result, error) {
	running := snap.current
	if running == nil {
		var err error
		if running, err = r.runningSnapshot(ctx, w); err != nil {
			return nil, nil, err
		}
	}
	if running != nil {
		return running, nil, nil
	}
	// Nothing to install yet: the first snapshot is on its way, or failed.
	c := snap.condition
	apimeta.SetStatusCondition(&w.Status.Conditions, metav1.Condition{
		Type: v1alpha1.ConditionReady, Status: metav1.ConditionFalse, Reason: c.Reason, Message: c.Message,
	})
	w.Status.Message = c.Message
	w.Status.Phase = v1alpha1.PhasePending
	if c.Reason != reasonSnapshotPending && c.Reason != reasonTokenMissing {
		w.Status.Phase = v1alpha1.PhaseFailed
	}
	return nil, &ctrl.Result{RequeueAfter: snap.requeue}, nil
}

// setAddresses sets the addresses of w in its status: its citizens' side and
// back office, or for a party only its staff's instance, and its login. It
// returns the hosts, for what the reconcile derives from them.
func setAddresses(w *v1alpha1.RegelHet, domain string) hosts {
	h := hostsOf(w, domain)
	w.Status.URL = "https://" + h.burger + "/"
	w.Status.BackofficeURL = "https://" + h.backoffice + "/"
	if isParty(w) {
		// A party has one instance, for its staff, on its hostname itself,
		// and no citizens' side.
		w.Status.URL = ""
		w.Status.BackofficeURL = "https://" + partyHost(w, domain) + "/"
	}
	w.Status.LoginURL, w.Status.KeycloakSecret = "", ""
	w.Status.Fsc4bDiscoveryURL = ""
	if h.login != "" {
		w.Status.LoginURL = "https://" + h.login + "/"
		w.Status.KeycloakSecret = keycloakSecret(w)
	}
	return h
}

// organisatieOf is the Organisatie w belongs to, nil when it names none. A
// non-nil *ctrl.Result means the reconcile stops there: w was refused.
func (r *RegelHetReconciler) organisatieOf(ctx context.Context, w *v1alpha1.RegelHet) (*v1alpha1.Organisatie, *ctrl.Result, error) {
	if w.Spec.Organisatie == nil {
		apimeta.RemoveStatusCondition(&w.Status.Conditions, v1alpha1.ConditionOrganisatieFound)
		return nil, nil, nil
	}
	m, err := resolveOrganisatie(ctx, r.Client, r.Namespaces, r.Config.Domain, w)
	if err != nil {
		return nil, nil, err
	}
	apimeta.SetStatusCondition(&w.Status.Conditions, m.condition)
	if m.refused {
		refuse(w, m.condition.Reason, m.condition.Message)
		return nil, &ctrl.Result{}, nil
	}
	return m.organisatie, nil, nil
}

// executorOf is, for a party, the RegelHet of the executor it is linked
// to; nil for an executor. A non-nil *ctrl.Result means the reconcile stops there:
// the link is pending or refused.
func (r *RegelHetReconciler) executorOf(ctx context.Context, w *v1alpha1.RegelHet) (*v1alpha1.RegelHet, *ctrl.Result, error) {
	if !isParty(w) {
		return nil, nil, nil
	}
	link, err := resolveExecutor(ctx, r.Client, r.Namespaces, r.Config, w)
	if err != nil {
		return nil, nil, err
	}
	apimeta.SetStatusCondition(&w.Status.Conditions, link.condition)
	if link.pending() {
		// Without the executor's cell there is no peer, and a release
		// with no peer would run every cell of the case on its own.
		c := link.condition
		apimeta.SetStatusCondition(&w.Status.Conditions, metav1.Condition{
			Type: v1alpha1.ConditionReady, Status: metav1.ConditionFalse, Reason: c.Reason, Message: c.Message,
		})
		w.Status.Phase, w.Status.Message = v1alpha1.PhasePending, c.Message
		return nil, &ctrl.Result{RequeueAfter: partiesRequeue}, nil
	}
	if link.executor == nil {
		refuse(w, link.condition.Reason, link.condition.Message)
		return nil, &ctrl.Result{RequeueAfter: retryRequeue}, nil
	}
	return link.executor, nil, nil
}

// orZero is the result a helper stopped the reconcile with, or none.
func orZero(r *ctrl.Result) ctrl.Result {
	if r == nil {
		return ctrl.Result{}
	}
	return *r
}

// releaseRuns reports whether the HelmRelease name is ready on the values
// that name s: only then is an older snapshot no longer needed.
func (r *RegelHetReconciler) releaseRuns(ctx context.Context, namespace, name string, s *snapshot) bool {
	hr := &unstructured.Unstructured{}
	hr.SetGroupVersionKind(helmReleaseGVK)
	if err := r.Client.Get(ctx, client.ObjectKey{Namespace: namespace, Name: name}, hr); err != nil {
		return false
	}
	names, _, _ := unstructured.NestedSlice(hr.Object, "spec", "values", "case", "snapshot", "configMaps")
	if len(names) != len(s.configMaps) {
		return false
	}
	for i, n := range names {
		if n != s.configMaps[i] {
			return false
		}
	}
	observed, _, _ := unstructured.NestedInt64(hr.Object, "status", "observedGeneration")
	ready, _ := condition(hr, "Ready")
	return ready && observed == hr.GetGeneration()
}

// apply server-side applies obj, owned by w.
func (r *RegelHetReconciler) apply(ctx context.Context, w *v1alpha1.RegelHet, obj *unstructured.Unstructured) error {
	return applyOwned(ctx, r.Client, r.Scheme, w, obj)
}

// regelhetRefusal is why the plugin refuses w before it makes anything for
// it: a spec it cannot run, stable mode on staging certificates, or an
// address or a name another object has. Empty when it accepts w. An
// organisatie lists no RegelHet the plugin refuses.
func regelhetRefusal(ctx context.Context, c client.Reader, cfg pluginConfig, w *v1alpha1.RegelHet) (reason, message string, err error) {
	if err := validateSpec(w, cfg.Domain); err != nil {
		return reasonInvalidSpec, err.Error(), nil
	}
	if usesKeycloak(w) && cfg.ACME != acmeProduction {
		// The server reads Keycloak's discovery document at start, over
		// HTTPS, and does not trust a Let's Encrypt staging certificate:
		// it would never start.
		return reasonStableNeedsProductionCerts, fmt.Sprintf(
			"auth.mode %s logs in through Keycloak over HTTPS, and this installation's certificates come from Let's Encrypt %s, which the server does not trust; set ACME to production, or use auth.mode test", w.Spec.Auth.Mode, cfg.ACME), nil
	}
	return addressTakenBy(ctx, c, cfg.Domain, w, regelhetAddresses(w, cfg.Domain))
}

// regelhetStatus points at the status of w.
func regelhetStatus(w *v1alpha1.RegelHet) status {
	return statusOf(&w.Status.Phase, &w.Status.Message, &w.Status.Conditions)
}

// refuse marks w failed for reason, and makes nothing for it.
func refuse(w *v1alpha1.RegelHet, reason, message string) {
	regelhetStatus(w).refuse(reason, message)
}

// chartMissingMarker is what helm-controller says on a HelmRelease whose
// source has no chart at the path: "HelmChart ... is not ready: invalid
// chart reference: stat .../charts/regelhet: no such file or directory".
const chartMissingMarker = "invalid chart reference"
