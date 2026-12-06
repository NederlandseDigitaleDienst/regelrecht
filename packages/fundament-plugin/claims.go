// Two kinds of objects claim addresses on the cluster: a RegelHet and an
// Organisatie. Which object an address belongs to when two want it.

package main

import (
	"context"
	"fmt"

	"sigs.k8s.io/controller-runtime/pkg/client"

	"code.digitaledienst.overheid.nl/regelrecht/fieldlab-2026/packages/fundament-plugin/api/v1alpha1"
)

// claimant is an object that holds addresses and a Helm release name: a
// RegelHet or an Organisatie.
type claimant struct {
	kind string
	obj  client.Object
	// addresses are its hosts.
	addresses []string
}

func (c claimant) String() string { return c.kind + " " + objectID(c.obj) }

// claimants are every RegelHet and Organisatie on the cluster that is not
// being deleted.
func claimants(ctx context.Context, c client.Reader, domain string) ([]claimant, error) {
	var ws v1alpha1.RegelHetList
	if err := c.List(ctx, &ws); err != nil {
		return nil, fmt.Errorf("list regelhets: %w", err)
	}
	var os v1alpha1.OrganisatieList
	if err := c.List(ctx, &os); err != nil {
		return nil, fmt.Errorf("list organisaties: %w", err)
	}
	out := make([]claimant, 0, len(ws.Items)+len(os.Items))
	for i := range ws.Items {
		w := &ws.Items[i]
		if w.DeletionTimestamp.IsZero() {
			out = append(out, claimant{kind: "RegelHet", obj: w, addresses: regelhetAddresses(w, domain)})
		}
	}
	for i := range os.Items {
		o := &os.Items[i]
		if o.DeletionTimestamp.IsZero() {
			out = append(out, claimant{kind: "Organisatie", obj: o, addresses: organisatieHosts(o, domain).all()})
		}
	}
	return out, nil
}

// regelhetAddresses are the hosts of w. A party (parties.go) serves only on
// its hostname, but claims the employees' address too, as any RegelHet does.
func regelhetAddresses(w *v1alpha1.RegelHet, domain string) []string {
	return hostsOf(w, domain).all()
}

// addressTakenBy returns a reason and a message when another RegelHet or
// Organisatie has an address of obj (whose addresses are mine) or, in the same
// namespace, its name, and "" when none does. Of two the older keeps it, and
// between two made at the same second the first by namespace and name, so the
// answer does not depend on which one is reconciled first.
func addressTakenBy(ctx context.Context, c client.Reader, domain string, obj client.Object, mine []string) (reason, message string, err error) {
	all, err := claimants(ctx, c, domain)
	if err != nil {
		return "", "", err
	}
	for _, o := range all {
		if o.obj.GetUID() == obj.GetUID() || !comesFirst(o.obj, obj) {
			continue
		}
		if shareAnAddress(mine, o.addresses) {
			return reasonHostnameInUse, fmt.Sprintf("the hostname gives an address %s has already", o), nil
		}
		if o.obj.GetNamespace() == obj.GetNamespace() && o.obj.GetName() == obj.GetName() {
			return reasonNameInUse, fmt.Sprintf("%s has this name in this namespace already, and the two would share a Helm release", o), nil
		}
	}
	return "", "", nil
}

func comesFirst(a, b client.Object) bool {
	ta, tb := a.GetCreationTimestamp(), b.GetCreationTimestamp()
	if !ta.Equal(&tb) {
		return ta.Before(&tb)
	}
	return objectID(a) < objectID(b)
}

// shareAnAddress reports whether a and b have an address in common.
func shareAnAddress(a, b []string) bool {
	for _, x := range a {
		for _, y := range b {
			if x == y {
				return true
			}
		}
	}
	return false
}
