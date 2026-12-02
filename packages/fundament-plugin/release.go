// Running a Helm release for a RegelHet or an Organisatie and settling its
// status from the release and its pods, which the two reconcilers share.

package main

import (
	"context"
	"fmt"
	"strings"
	"time"

	corev1 "k8s.io/api/core/v1"
	apimeta "k8s.io/apimachinery/pkg/api/meta"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime"
	ctrl "sigs.k8s.io/controller-runtime"
	"sigs.k8s.io/controller-runtime/pkg/client"
	"sigs.k8s.io/controller-runtime/pkg/controller/controllerutil"

	"code.digitaledienst.overheid.nl/regelrecht/fieldlab-2026/packages/fundament-plugin/api/v1alpha1"
)

// status points at the phase, message and conditions of the status of a
// RegelHet or an Organisatie, which the two settle the same way.
type status struct {
	phase      *string
	message    *string
	conditions *[]metav1.Condition
}

func statusOf(phase, message *string, conditions *[]metav1.Condition) status {
	return status{phase: phase, message: message, conditions: conditions}
}

// refuse marks the object failed for reason.
func (s status) refuse(reason, message string) {
	*s.phase = v1alpha1.PhaseFailed
	*s.message = message
	apimeta.SetStatusCondition(s.conditions, metav1.Condition{
		Type: v1alpha1.ConditionReady, Status: metav1.ConditionFalse, Reason: reason, Message: message,
	})
}

// releaseDeps is what runRelease needs of a reconciler.
type releaseDeps struct {
	Client client.Client
	Scheme *runtime.Scheme
	Now    time.Time
}

// runRelease applies objects, owned by owner, and settles the status from the
// HelmRelease and the pods of the release: Ready once the release is, Failed
// once Flux gave up or a container keeps failing, Pending before.
//
// afterRelease, when not nil, runs once the release condition is known, and
// says how soon to look again (0 is on events only): the parties of a
// RegelHet.
func runRelease(ctx context.Context, d releaseDeps, owner client.Object, version string, objects []*unstructured.Unstructured, s status,
	afterRelease func(released metav1.Condition) (time.Duration, error)) (ctrl.Result, error) {
	for _, obj := range objects {
		if err := applyOwned(ctx, d.Client, d.Scheme, owner, obj); err != nil {
			return ctrl.Result{}, err
		}
	}
	released := releaseCondition(ctx, d.Client, owner, version)
	apimeta.SetStatusCondition(s.conditions, released)
	var requeue time.Duration
	if afterRelease != nil {
		var err error
		if requeue, err = afterRelease(released); err != nil {
			return ctrl.Result{}, err
		}
	}
	problem, err := releasePodProblem(ctx, d.Client, owner, d.Now)
	if err != nil {
		return ctrl.Result{}, err
	}
	if problem != nil {
		// Said within seconds, where Helm would only give up after its
		// timeout. The release goes on trying; once the pods run, the next
		// event clears this.
		s.refuse(reasonNotStarting, fmt.Sprintf("%s (%s)", problem.Message, problem.Reason))
		return ctrl.Result{RequeueAfter: requeue}, nil
	}

	ready := metav1.Condition{Type: v1alpha1.ConditionReady, Status: released.Status, Reason: released.Reason, Message: released.Message}
	apimeta.SetStatusCondition(s.conditions, ready)
	*s.message = released.Message
	switch released.Reason {
	case reasonReleaseReady:
		*s.phase = v1alpha1.PhaseReady
	case reasonReleaseStalled, reasonChartNotInCommit:
		*s.phase = v1alpha1.PhaseFailed
	default:
		*s.phase = v1alpha1.PhasePending
	}
	// A change of the HelmRelease's status is an event of an owned object,
	// so nothing needs to be polled, unless afterRelease asked for it.
	return ctrl.Result{RequeueAfter: requeue}, nil
}

// applyOwned server-side applies obj, owned by owner.
func applyOwned(ctx context.Context, c client.Client, scheme *runtime.Scheme, owner client.Object, obj *unstructured.Unstructured) error {
	if err := controllerutil.SetControllerReference(owner, obj, scheme); err != nil {
		return fmt.Errorf("own %s %s: %w", obj.GetKind(), obj.GetName(), err)
	}
	//nolint:staticcheck // client.Apply with an unstructured object is the simplest SSA path here.
	if err := c.Patch(ctx, obj, client.Apply, client.FieldOwner(fieldOwner), client.ForceOwnership); err != nil {
		return fmt.Errorf("apply %s %s/%s: %w", obj.GetKind(), obj.GetNamespace(), obj.GetName(), err)
	}
	return nil
}

// releaseCondition is ReleaseReady: the HelmRelease's Ready, with Stalled
// (Flux gave up until the spec changes) as a failure of its own.
// owner is a RegelHet or an Organisatie, and version its spec.version.
func releaseCondition(ctx context.Context, reader client.Reader, owner client.Object, version string) metav1.Condition {
	c := metav1.Condition{Type: v1alpha1.ConditionReleaseReady, Status: metav1.ConditionFalse, Reason: reasonReleasePending}
	hr := &unstructured.Unstructured{}
	hr.SetGroupVersionKind(helmReleaseGVK)
	if err := reader.Get(ctx, client.ObjectKeyFromObject(owner), hr); err != nil {
		c.Message = "the HelmRelease is not readable yet: " + err.Error()
		return c
	}
	ready, msg := condition(hr, "Ready")
	stalled, stalledMsg := condition(hr, "Stalled")
	c.Message = "Flux: " + msg
	switch {
	case ready:
		c.Status, c.Reason = metav1.ConditionTrue, reasonReleaseReady
	case stalled:
		c.Reason, c.Message = reasonReleaseStalled, "Flux gave up: "+stalledMsg
	case version != "" && strings.Contains(msg, chartMissingMarker):
		// Flux retries this forever without stalling, while the commit
		// will never get a chart.
		c.Reason = reasonChartNotInCommit
		c.Message = fmt.Sprintf("commit %s has no %s, so it cannot run here; choose a later commit or leave version empty (Flux: %s)", version, chartPath, msg)
	}
	return c
}

// deleteChartSecret deletes the Secret <release>-<component> that the Job of
// the chart generated for the release key, once its object is gone. Only a
// Secret with the chart's labels for this release and component is deleted,
// and only the one that was read (its UID).
func deleteChartSecret(ctx context.Context, secrets client.Reader, c client.Client, key client.ObjectKey, component string) error {
	var secret corev1.Secret
	name := client.ObjectKey{Namespace: key.Namespace, Name: key.Name + "-" + component}
	if err := secrets.Get(ctx, name, &secret); err != nil {
		return client.IgnoreNotFound(err)
	}
	l := secret.Labels
	if (l[appLabel] != secretAppName && l[appLabel] != appName) || l[instanceLabel] != key.Name || l[componentLabel] != component {
		return nil
	}
	err := c.Delete(ctx, &secret, client.Preconditions{UID: &secret.UID})
	if err := client.IgnoreNotFound(err); err != nil {
		return fmt.Errorf("delete the Secret %s: %w", name, err)
	}
	return nil
}
