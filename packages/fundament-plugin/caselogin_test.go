package main

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"context"
	"fmt"
	"strings"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	batchv1 "k8s.io/api/batch/v1"
	corev1 "k8s.io/api/core/v1"
	apimeta "k8s.io/apimachinery/pkg/api/meta"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"

	"code.digitaledienst.overheid.nl/regelrecht/fieldlab-2026/packages/fundament-plugin/api/v1alpha1"
)

// tarGz packs files as a snapshot holds them.
func tarGz(t *testing.T, files map[string]string) []byte {
	t.Helper()
	var buf bytes.Buffer
	gz := gzip.NewWriter(&buf)
	tw := tar.NewWriter(gz)
	for name, text := range files {
		require.NoError(t, tw.WriteHeader(&tar.Header{Name: name, Mode: 0o644, Size: int64(len(text)), Typeflag: tar.TypeReg}))
		_, err := tw.Write([]byte(text))
		require.NoError(t, err)
	}
	require.NoError(t, tw.Close())
	require.NoError(t, gz.Close())
	return buf.Bytes()
}

const kvkManifest = "repo_root: ../..\ndirectories:\n  casussen: case/casussen\n  cells/kvk: case/cellen/kvk\n"

// A case like the Napp: a login step, a register that issued user names
// with a KvK number, and a Chamber of Commerce cell with the names.
const stepCase = `cel: loket
inloggen:
  feit: wet_digitale_overheid#15#authenticatie_verricht
  sleutel: kvk_nummer
  veld: kvk_nummer_opgegeven
  inlogstap: {cel: dienst, toegang: r#4#toegang, dienst: urn:x}
andere_cellen:
  - cel: kvk
    begin:
      executogrammen:
        - feit: k#1#ingeschreven
          velden: {kvk_nummer: '90123456', naam: Vereniging Maasstad Vooruit}
        - feit: k#1#ingeschreven
          velden: {kvk_nummer: '90200000', naam: Vereniging Zonder Middel}
  - cel: dienst
    begin:
      executogrammen:
        - feit: r#2#machtiging
          velden: {gebruikersnaam: maasstad-vooruit, kvk_nummer: '90123456'}
`

func TestTheLoginOfACaseWithAStepGivesItsUsersAndTheirNumbers(t *testing.T) {
	t.Parallel()
	data := tarGz(t, map[string]string{
		"case/napp/bron.yaml":            kvkManifest,
		"case/casussen/napp.yaml":        stepCase,
		"case/cellen/kvk/reductie.yaml":  "x: 1\n",
		"case/casussen/sub/no-case.yaml": "cel: not-this-one\n",
	})
	login, err := readCaseLogin(data, "case/napp/bron.yaml")
	require.NoError(t, err)
	assert.Equal(t, "kvk_nummer", login.Key)
	assert.True(t, login.Step)
	assert.Equal(t, []caseApplicant{
		{Number: "90123456", Name: "Vereniging Maasstad Vooruit", Username: "maasstad-vooruit"},
	}, login.Applicants, "only who has a user name at the step can pass it")
}

func TestTheLoginOfACaseWithoutAStepNamesItsApplicantsByNumber(t *testing.T) {
	t.Parallel()
	c := `cel: gemeente
inloggen: {feit: f, sleutel: kvk_nummer, veld: kvk_nummer}
begin:
  executogrammen:
    - velden: {kvk_nummer: '99990011', handelsnaam: Bakkerij De Wilg}
    - velden: {kvk_nummer: 99990022}
`
	data := tarGz(t, map[string]string{"case/napp/bron.yaml": kvkManifest, "case/casussen/b.yaml": c})
	login, err := readCaseLogin(data, "case/napp/bron.yaml")
	require.NoError(t, err)
	assert.Equal(t, []caseApplicant{
		{Number: "99990011", Name: "Bakkerij De Wilg", Username: "kvk-99990011"},
		{Number: "99990022", Username: "kvk-99990022"},
	}, login.Applicants)
	assert.False(t, login.Step)
}

func TestACaseOnBsnHasNoLoginKey(t *testing.T) {
	t.Parallel()
	data := tarGz(t, map[string]string{"case/napp/bron.yaml": kvkManifest, "case/casussen/p.yaml": "cel: gemeente\n"})
	login, err := readCaseLogin(data, "case/napp/bron.yaml")
	require.NoError(t, err)
	assert.Equal(t, &caseLogin{}, login)
}

func TestStableModeOnAKvkCaseSetsTheClaimAndTheTestApplicants(t *testing.T) {
	t.Parallel()
	w := stable(newRegelHet("napp", "napp"), true)
	snap := &snapshot{commit: testCommit, configMaps: []string{"napp-case-1-0"}, login: &caseLogin{
		Key:        "kvk_nummer",
		Applicants: []caseApplicant{{Number: "90123456", Name: "Vereniging Maasstad Vooruit", Username: "maasstad-vooruit"}},
	}}
	values := chartValues(w, validConfig(), snap)
	assert.Equal(t, "kvk_nummer", values["regelhet"].(map[string]any)["subjectClaim"])
	assert.Equal(t, []any{map[string]any{"username": "maasstad-vooruit", "number": "90123456", "name": "Vereniging Maasstad Vooruit"}},
		values["keycloak"].(map[string]any)["testApplicants"])

	// Without test accounts no applicants; in test mode the server reads
	// the key from the case itself.
	w.Spec.Auth.TestAccounts = false
	assert.NotContains(t, chartValues(w, validConfig(), snap)["keycloak"], "testApplicants")
	w.Spec.Auth = v1alpha1.Auth{}
	assert.NotContains(t, chartValues(w, validConfig(), snap), "regelhet")
}

// The login of the case goes from the snapshot into the values of a release
// with Keycloak, and stays there on a later reconcile, from the ConfigMaps.
// A case with a login step runs in test mode with Keycloak.
func TestTheKeycloakReleaseOfAKvkCaseGetsItsClaimFromTheSnapshot(t *testing.T) {
	t.Parallel()
	w := newRegelHet("napp", "napp")
	w.Spec.Auth = v1alpha1.Auth{Mode: v1alpha1.AuthTestKeycloak, TestAccounts: true}
	w.Spec.Manifest.Path = "case/napp/bron.yaml"
	r := newBareReconciler(t, w)
	r.Config.ACME = acmeProduction
	data := tarGz(t, map[string]string{"case/napp/bron.yaml": kvkManifest, "case/casussen/napp.yaml": stepCase})
	r.Logs = func(context.Context, string, string, string) ([]byte, error) { return snapshotLog(data), nil }
	reconcileOnce(t, r, w)
	finishJob(t, r.Client, w, batchv1.JobComplete, &corev1.Pod{})
	for range 2 {
		got := reconcileOnce(t, r, w)
		require.NotNil(t, got.Status.Snapshot)
		hr, err := helmRelease(t, r.Client, "napp")
		require.NoError(t, err)
		claim, _, _ := unstructured.NestedString(hr.Object, "spec", "values", "regelhet", "subjectClaim")
		assert.Equal(t, "kvk_nummer", claim)
		users, _, _ := unstructured.NestedSlice(hr.Object, "spec", "values", "keycloak", "testApplicants")
		assert.Len(t, users, 1)
		mode, _, _ := unstructured.NestedString(hr.Object, "spec", "values", "regelhet", "mode")
		assert.Equal(t, "test", mode, "test mode with Keycloak keeps the test clock")
		login, _, _ := unstructured.NestedString(hr.Object, "spec", "values", "regelhet", "login")
		assert.Equal(t, "oidc", login)
	}
}

// Stable mode refuses a case with a simulated login step once the snapshot
// shows it, and installs nothing for it.
func TestStableModeRefusesACaseWithALoginStep(t *testing.T) {
	t.Parallel()
	w := stable(newRegelHet("napp", "napp"), true)
	w.Spec.Manifest.Path = "case/napp/bron.yaml"
	r := newBareReconciler(t, w)
	r.Config.ACME = acmeProduction
	data := tarGz(t, map[string]string{"case/napp/bron.yaml": kvkManifest, "case/casussen/napp.yaml": stepCase})
	r.Logs = func(context.Context, string, string, string) ([]byte, error) { return snapshotLog(data), nil }
	reconcileOnce(t, r, w)
	finishJob(t, r.Client, w, batchv1.JobComplete, &corev1.Pod{})
	got := reconcileOnce(t, r, w)
	assert.Equal(t, v1alpha1.PhaseFailed, got.Status.Phase)
	assert.Equal(t, reasonStableLoginStep, apimeta.FindStatusCondition(got.Status.Conditions, v1alpha1.ConditionReady).Reason)
	assert.Contains(t, got.Status.Message, "inloggen.inlogstap")
	_, err := helmRelease(t, r.Client, "napp")
	assert.Error(t, err, "no release for a refused RegelHet")
}

func TestTestModeWithKeycloakHasALoginHostAndKeepsTheTestClock(t *testing.T) {
	t.Parallel()
	w := newRegelHet("a", "a")
	w.Spec.Auth = v1alpha1.Auth{Mode: v1alpha1.AuthTestKeycloak}
	assert.NotEmpty(t, hostsOf(w, validConfig().Domain).login)
	values := chartValues(w, validConfig(), nil)
	assert.Equal(t, map[string]any{"mode": "test", "login": "oidc"}, values["regelhet"])
	assert.Equal(t, true, values["keycloak"].(map[string]any)["enabled"])
	// Only stable mode refuses a login step.
	step := &snapshot{login: &caseLogin{Key: "kvk_nummer", Step: true}}
	reason, _ := loginStepRefusal(w, step)
	assert.Empty(t, reason)
	reason, _ = loginStepRefusal(stable(newRegelHet("b", "b"), false), step)
	assert.Equal(t, reasonStableLoginStep, reason)
	// The test login of a party, and the test Activatiedienst of fsc4b,
	// would let anyone in past the Keycloak.
	w.Spec.Fsc4b.Enabled = true
	assert.ErrorContains(t, validateSpec(w, validConfig().Domain), "auth.mode test)")
}

// A number keeps its text as written, as the server reads it: an unquoted
// leading zero is no octal number. A name loses what Keycloak refuses in a
// first name, and a value the chart's schema would refuse is left out.
func TestApplicantsKeepTheNumberAsWrittenAndANameKeycloakTakes(t *testing.T) {
	t.Parallel()
	c := `cel: gemeente
inloggen: {feit: f, sleutel: kvk_nummer, veld: kvk_nummer}
begin:
  executogrammen:
    - velden: {kvk_nummer: 01234567, handelsnaam: "Bakker & Zn. (Wilgendaal) ${x}"}
    - velden: {kvk_nummer: '1234 5678', handelsnaam: Spaties}
    - velden: {kvk_nummer: 99990022}
`
	data := tarGz(t, map[string]string{"case/napp/bron.yaml": kvkManifest, "case/casussen/b.yaml": c})
	login, err := readCaseLogin(data, "case/napp/bron.yaml")
	require.NoError(t, err)
	assert.Equal(t, []caseApplicant{
		{Number: "01234567", Name: "Bakker Zn. Wilgendaal x", Username: "kvk-01234567"},
		{Number: "99990022", Username: "kvk-99990022"},
	}, login.Applicants)
}

func TestASnapshotThatUnpacksBeyondTheCapIsRefused(t *testing.T) {
	// Repetitive text packs to a fraction of its size: the packed cap alone
	// would let it through.
	big := strings.Repeat("a: b\n", snapshotMaxUnpacked/5+1)
	data := tarGz(t, map[string]string{"casussen/groot.yaml": big})
	if len(data) > snapshotMaxBytes {
		t.Fatalf("the test snapshot packs to %d bytes, beyond the packed cap", len(data))
	}
	if _, err := yamlFiles(data); err == nil || !strings.Contains(err.Error(), "unpacked") {
		t.Fatalf("want a refusal for the unpacked size, got %v", err)
	}
}

func TestManyEmptyYamlFilesCountTowardsTheCap(t *testing.T) {
	// Empty files add no content, but each adds a name to the map.
	name := strings.Repeat("n", 990)
	files := map[string]string{}
	for i := 0; i*1000 <= snapshotMaxUnpacked; i++ {
		files[fmt.Sprintf("casussen/%s%08d.yaml", name, i)] = ""
	}
	if _, err := yamlFiles(tarGz(t, files)); err == nil || !strings.Contains(err.Error(), "unpacked") {
		t.Fatalf("want a refusal for the unpacked size, got %v", err)
	}
}
