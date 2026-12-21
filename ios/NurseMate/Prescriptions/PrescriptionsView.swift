import PhotosUI
import SwiftUI

/// A patient's prescriptions, with photos of their pages.
struct PrescriptionsView: View {
    let patientID: UUID

    @Environment(SessionStore.self) private var session
    @State private var changes = 0
    @State private var isAdding = false
    @State private var adding: Prescription?
    @State private var uploading: UUID?
    @State private var errorMessage: String?

    var body: some View {
        RemoteContent(id: changes) {
            try await session.call { [patientID] in try await $0.prescriptions(of: patientID, token: $1) }
        } content: { prescriptions in
            if prescriptions.isEmpty {
                ContentUnavailableView {
                    Label("No prescriptions yet", systemImage: "doc.text.image")
                } description: {
                    Text("Record the prescription, then photograph its pages.")
                } actions: {
                    Button("Add prescription") { isAdding = true }
                }
            } else {
                List {
                    if let errorMessage {
                        Label(errorMessage, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
                    }
                    ForEach(prescriptions) { prescription in
                        section(prescription)
                    }
                }
            }
        }
        .navigationTitle("Prescriptions")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            Button("Add prescription", systemImage: "plus") { isAdding = true }
        }
        .sheet(isPresented: $isAdding) {
            changes += 1
        } content: {
            PrescriptionForm(patientID: patientID)
        }
    }

    private func section(_ prescription: Prescription) -> some View {
        Section {
            if let until = prescription.details.validUntil {
                LabeledContent("Valid until", value: until.formatted)
            }
            if let notes = prescription.details.notes {
                Text(notes)
            }
            ForEach(Array(prescription.pages.enumerated()), id: \.element.id) { index, page in
                NavigationLink {
                    PagePhotoView(pageID: page.id, title: String(localized: "Page \(index + 1)"))
                } label: {
                    Label("Page \(index + 1)", systemImage: "doc.text.image")
                }
            }
            if uploading == prescription.id {
                HStack {
                    ProgressView()
                    Text("Sending the photo…")
                }
            } else {
                AddPageButton { photo in upload(photo, to: prescription) }
            }
        } header: {
            Text(prescription.title)
        } footer: {
            if prescription.pages.isEmpty {
                Text("No page photographed yet.")
            }
        }
    }

    private func upload(_ photo: PreparedPhoto?, to prescription: Prescription) {
        guard let photo else {
            errorMessage = String(localized: "This photo can’t be used. Try another one.")
            return
        }
        uploading = prescription.id
        Task {
            do {
                try await session.call { try await $0.addPage(photo, to: prescription.id, token: $1) }
                errorMessage = nil
                changes += 1
            } catch {
                errorMessage = (error as? APIError ?? .unexpected).localizedDescription
            }
            uploading = nil
        }
    }
}

/// Adds a page from the camera or from the photo library.
private struct AddPageButton: View {
    let add: (PreparedPhoto?) -> Void

    @State private var isTakingPhoto = false
    @State private var isPicking = false
    @State private var picked: PhotosPickerItem?

    var body: some View {
        Menu {
            if UIImagePickerController.isSourceTypeAvailable(.camera) {
                Button("Take a photo", systemImage: "camera") { isTakingPhoto = true }
            }
            Button("Choose a photo", systemImage: "photo") { isPicking = true }
        } label: {
            Label("Add a page", systemImage: "plus.viewfinder")
        }
        .photosPicker(
            isPresented: $isPicking, selection: $picked, matching: .images, preferredItemEncoding: .compatible
        )
        .onChange(of: picked) {
            guard let picked else { return }
            self.picked = nil
            Task {
                let data = try? await picked.loadTransferable(type: Data.self)
                add(data.flatMap(PreparedPhoto.init(data:)))
            }
        }
        .fullScreenCover(isPresented: $isTakingPhoto) {
            CameraPicker { image in
                isTakingPhoto = false
                if let image { add(PreparedPhoto(image: image)) }
            }
            .ignoresSafeArea()
        }
    }
}
